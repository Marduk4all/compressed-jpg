//! JPEG auf Ebene der quantisierten DCT-Koeffizienten lesen und schreiben
//! (ITU-T T.81), ohne den Umweg über Pixel. Grundlage für
//! - verlustfreies Neuverpacken (Profil `lossless`): gleiche Koeffizienten,
//!   gleiche Tabellen, nur optimale Huffman-Codes → pixelidentisch, kleiner;
//! - später (M4c) Neuquantisierung direkt im DCT-Raum.
//!
//! Lesen: Baseline (SOF0/SOF1) und progressiv (SOF2) mit Huffman-Kodierung,
//! 8 Bit, 1 oder 3 Komponenten, Restart-Marker, Verfeinerungsscans.
//! Schreiben: Baseline (ein verschachtelter Scan) oder progressiv (Scan-Folge
//! wie libjpeg), optimierte Huffman-Tabellen (Annex K.2), keine Restart-Marker.
//!
//! Selbst geschrieben: Keine reine Rust-Crate liefert die Koeffizienten
//! (jpeg-decoder und zune-jpeg dekodieren nur bis zu Pixeln).

use rayon::prelude::*;
use tiu_compressed_jpg_core::Error;

fn bad(msg: &str) -> Error {
    Error::Unsupported(format!("JPEG coefficients: {msg}"))
}

/// Eine Bildkomponente mit allen Blöcken (Zickzack-Reihenfolge, quantisiert).
#[derive(Debug, Clone, PartialEq)]
pub struct Component {
    pub id: u8,
    pub h: u8,
    pub v: u8,
    /// Index der Quantisierungstabelle.
    pub tq: u8,
    /// Blöcke je Zeile/Spalte, auf ganze MCUs aufgefüllt.
    pub blocks_w: usize,
    pub blocks_h: usize,
    pub blocks: Vec<[i16; 64]>,
}

/// Ein JPEG als Koeffizienten.
#[derive(Debug, Clone, PartialEq)]
pub struct CoefImage {
    pub width: usize,
    pub height: usize,
    pub components: Vec<Component>,
    /// Quantisierungstabellen in Zickzack-Reihenfolge.
    pub qtables: [Option<[u16; 64]>; 4],
}

impl CoefImage {
    fn hmax(&self) -> usize {
        self.components
            .iter()
            .map(|c| c.h as usize)
            .max()
            .unwrap_or(1)
    }
    fn vmax(&self) -> usize {
        self.components
            .iter()
            .map(|c| c.v as usize)
            .max()
            .unwrap_or(1)
    }
    /// MCUs je Zeile und Spalte bei verschachtelter Kodierung.
    fn mcus(&self) -> (usize, usize) {
        (
            self.width.div_ceil(8 * self.hmax()),
            self.height.div_ceil(8 * self.vmax()),
        )
    }
    /// Blöcke, die bei nicht verschachtelter Kodierung tatsächlich vorkommen.
    fn scan_blocks(&self, c: &Component) -> (usize, usize) {
        if self.components.len() == 1 {
            return (c.blocks_w, c.blocks_h);
        }
        let xi = (self.width * c.h as usize).div_ceil(self.hmax());
        let yi = (self.height * c.v as usize).div_ceil(self.vmax());
        (xi.div_ceil(8), yi.div_ceil(8))
    }
}

// ---------------------------------------------------------------- Huffman

#[derive(Debug, Clone, Default)]
struct HuffDec {
    /// Größter Code je Länge (−1 = keiner), Index 1–16.
    maxcode: [i32; 18],
    /// Erster Code je Länge.
    mincode: [i32; 17],
    /// Position des ersten Wertes je Länge in `vals`.
    valptr: [usize; 17],
    vals: Vec<u8>,
}

impl HuffDec {
    fn new(counts: &[u8; 16], vals: &[u8]) -> HuffDec {
        let mut d = HuffDec {
            vals: vals.to_vec(),
            ..HuffDec::default()
        };
        let mut code = 0i32;
        let mut k = 0usize;
        for l in 1..=16 {
            let n = counts[l - 1] as usize;
            if n == 0 {
                d.maxcode[l] = -1;
            } else {
                d.valptr[l] = k;
                d.mincode[l] = code;
                code += n as i32;
                k += n;
                d.maxcode[l] = code - 1;
            }
            code <<= 1;
        }
        d.maxcode[17] = i32::MAX;
        d
    }
}

// ---------------------------------------------------------------- Bits lesen

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    acc: u64,
    n: u32,
    /// Auf einen Marker gestoßen: ab hier nur noch Nullbits.
    marker: bool,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8], pos: usize) -> Self {
        BitReader {
            data,
            pos,
            acc: 0,
            n: 0,
            marker: false,
        }
    }

    fn fill(&mut self) {
        while self.n <= 56 {
            let mut byte = 0u8;
            if !self.marker && self.pos < self.data.len() {
                byte = self.data[self.pos];
                if byte == 0xFF {
                    let next = self.data.get(self.pos + 1).copied().unwrap_or(0);
                    if next == 0x00 {
                        self.pos += 2;
                    } else {
                        // Marker: nicht verbrauchen
                        self.marker = true;
                        byte = 0;
                    }
                } else {
                    self.pos += 1;
                }
            }
            self.acc |= (byte as u64) << (56 - self.n);
            self.n += 8;
        }
    }

    fn bit(&mut self) -> u32 {
        if self.n == 0 {
            self.fill();
        }
        let b = (self.acc >> 63) as u32;
        self.acc <<= 1;
        self.n -= 1;
        b
    }

    fn bits(&mut self, count: u32) -> u32 {
        if count == 0 {
            return 0;
        }
        if self.n < count {
            self.fill();
        }
        let v = (self.acc >> (64 - count)) as u32;
        self.acc <<= count;
        self.n -= count;
        v
    }

    fn decode(&mut self, t: &HuffDec) -> Result<u8, Error> {
        let mut code = 0i32;
        for l in 1..=16 {
            code = (code << 1) | self.bit() as i32;
            if t.maxcode[l] >= 0 && code <= t.maxcode[l] {
                let idx = t.valptr[l] + (code - t.mincode[l]) as usize;
                return t
                    .vals
                    .get(idx)
                    .copied()
                    .ok_or_else(|| bad("bad Huffman code"));
            }
        }
        Err(bad("bad Huffman code"))
    }

    /// Nach einem Restart-Intervall: Restbits verwerfen, RSTn überspringen.
    fn restart(&mut self) -> Result<(), Error> {
        self.acc = 0;
        self.n = 0;
        self.marker = false;
        // Füllbytes 0xFF überspringen
        while self.data.get(self.pos) == Some(&0xFF) && self.data.get(self.pos + 1) == Some(&0xFF) {
            self.pos += 1;
        }
        match (self.data.get(self.pos), self.data.get(self.pos + 1)) {
            (Some(0xFF), Some(m)) if (0xD0..=0xD7).contains(m) => {
                self.pos += 2;
                Ok(())
            }
            _ => Err(bad("missing restart marker")),
        }
    }

    /// Position nach dem Scan (am nächsten Marker).
    fn end(&self) -> usize {
        let mut p = self.pos;
        while p + 1 < self.data.len() {
            if self.data[p] == 0xFF
                && self.data[p + 1] != 0
                && !(0xD0..=0xD7).contains(&self.data[p + 1])
            {
                return p;
            }
            p += 1;
        }
        self.data.len()
    }
}

fn extend(v: u32, s: u32) -> i32 {
    if s == 0 {
        return 0;
    }
    let v = v as i32;
    if v < (1 << (s - 1)) {
        v - (1 << s) + 1
    } else {
        v
    }
}

// ---------------------------------------------------------------- Dekodieren

struct ScanComp {
    idx: usize,
    td: usize,
    ta: usize,
}

/// Liest alle DCT-Koeffizienten eines JPEG.
pub fn decode(data: &[u8]) -> Result<CoefImage, Error> {
    if data.get(0..2) != Some(&[0xFF, 0xD8]) {
        return Err(bad("not a JPEG"));
    }
    let mut img: Option<CoefImage> = None;
    let mut qtables: [Option<[u16; 64]>; 4] = [None; 4];
    let mut dc_tables: [Option<HuffDec>; 4] = Default::default();
    let mut ac_tables: [Option<HuffDec>; 4] = Default::default();
    let mut restart_interval = 0usize;
    let mut progressive = false;
    let mut i = 2;
    loop {
        while data.get(i) == Some(&0xFF) && data.get(i + 1) == Some(&0xFF) {
            i += 1;
        }
        if data.get(i) != Some(&0xFF) {
            return Err(bad("marker expected"));
        }
        let m = *data.get(i + 1).ok_or_else(|| bad("truncated"))?;
        if m == 0xD9 {
            break;
        }
        if matches!(m, 0xD8 | 0x01 | 0xD0..=0xD7) {
            i += 2;
            continue;
        }
        let len = ((*data.get(i + 2).ok_or_else(|| bad("truncated"))? as usize) << 8)
            | *data.get(i + 3).ok_or_else(|| bad("truncated"))? as usize;
        let seg = data
            .get(i + 4..i + 2 + len)
            .ok_or_else(|| bad("truncated segment"))?;
        match m {
            0xDB => {
                let mut j = 0;
                while j < seg.len() {
                    let pq = seg[j] >> 4;
                    let id = (seg[j] & 15) as usize;
                    let n = if pq == 0 { 64 } else { 128 };
                    let v = seg.get(j + 1..j + 1 + n).ok_or_else(|| bad("DQT"))?;
                    let mut t = [0u16; 64];
                    for (k, x) in t.iter_mut().enumerate() {
                        *x = if pq == 0 {
                            v[k] as u16
                        } else {
                            ((v[2 * k] as u16) << 8) | v[2 * k + 1] as u16
                        };
                    }
                    if id < 4 {
                        qtables[id] = Some(t);
                    }
                    j += 1 + n;
                }
            }
            0xC4 => {
                let mut j = 0;
                while j < seg.len() {
                    let class = seg[j] >> 4;
                    let id = (seg[j] & 15) as usize;
                    let counts: [u8; 16] = seg
                        .get(j + 1..j + 17)
                        .ok_or_else(|| bad("DHT"))?
                        .try_into()
                        .map_err(|_| bad("DHT"))?;
                    let n: usize = counts.iter().map(|&c| c as usize).sum();
                    let vals = seg.get(j + 17..j + 17 + n).ok_or_else(|| bad("DHT"))?;
                    if id < 4 {
                        let t = Some(HuffDec::new(&counts, vals));
                        if class == 0 {
                            dc_tables[id] = t;
                        } else {
                            ac_tables[id] = t;
                        }
                    }
                    j += 17 + n;
                }
            }
            0xDD => {
                restart_interval = ((seg[0] as usize) << 8) | seg[1] as usize;
            }
            0xC0..=0xC2 => {
                progressive = m == 0xC2;
                if seg[0] != 8 {
                    return Err(bad("only 8-bit JPEG"));
                }
                let height = ((seg[1] as usize) << 8) | seg[2] as usize;
                let width = ((seg[3] as usize) << 8) | seg[4] as usize;
                let nf = seg[5] as usize;
                if nf != 1 && nf != 3 {
                    return Err(bad("only 1 or 3 components"));
                }
                if width == 0 || height == 0 {
                    return Err(bad("unsupported size (DNL)"));
                }
                let mut comps = Vec::new();
                for k in 0..nf {
                    let b = seg.get(6 + 3 * k..9 + 3 * k).ok_or_else(|| bad("SOF"))?;
                    let (h, v) = if nf == 1 {
                        (1, 1)
                    } else {
                        (b[1] >> 4, b[1] & 15)
                    };
                    if !(1..=4).contains(&h) || !(1..=4).contains(&v) {
                        return Err(bad("sampling factors"));
                    }
                    comps.push(Component {
                        id: b[0],
                        h,
                        v,
                        tq: b[2],
                        blocks_w: 0,
                        blocks_h: 0,
                        blocks: Vec::new(),
                    });
                }
                let mut ci = CoefImage {
                    width,
                    height,
                    components: comps,
                    qtables: [None; 4],
                };
                let (mx, my) = ci.mcus();
                let single = ci.components.len() == 1;
                for c in &mut ci.components {
                    if single {
                        c.blocks_w = width.div_ceil(8);
                        c.blocks_h = height.div_ceil(8);
                    } else {
                        c.blocks_w = mx * c.h as usize;
                        c.blocks_h = my * c.v as usize;
                    }
                    c.blocks = vec![[0i16; 64]; c.blocks_w * c.blocks_h];
                }
                img = Some(ci);
            }
            0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF => {
                return Err(bad("lossless/hierarchical/arithmetic JPEG"));
            }
            0xDA => {
                let ci = img.as_mut().ok_or_else(|| bad("SOS before SOF"))?;
                let ns = seg[0] as usize;
                let mut scomps = Vec::new();
                for k in 0..ns {
                    let id = seg[1 + 2 * k];
                    let t = seg[2 + 2 * k];
                    let idx = ci
                        .components
                        .iter()
                        .position(|c| c.id == id)
                        .ok_or_else(|| bad("unknown component in scan"))?;
                    scomps.push(ScanComp {
                        idx,
                        td: (t >> 4) as usize,
                        ta: (t & 15) as usize,
                    });
                }
                let p = 1 + 2 * ns;
                let (ss, se, ah, al) = (seg[p], seg[p + 1], seg[p + 2] >> 4, seg[p + 2] & 15);
                if !progressive && (ss != 0 || se != 63 || ah != 0 || al != 0) {
                    return Err(bad("unexpected spectral selection in baseline"));
                }
                let start = i + 2 + len;
                let end = decode_scan(
                    data,
                    start,
                    ci,
                    &scomps,
                    (ss as usize, se as usize, ah as u32, al as u32),
                    &dc_tables,
                    &ac_tables,
                    restart_interval,
                )?;
                i = end;
                continue;
            }
            _ => {}
        }
        i += 2 + len;
    }
    let mut ci = img.ok_or_else(|| bad("no frame"))?;
    ci.qtables = qtables;
    for c in &ci.components {
        if ci
            .qtables
            .get(c.tq as usize)
            .and_then(|t| t.as_ref())
            .is_none()
        {
            return Err(bad("missing quantization table"));
        }
    }
    Ok(ci)
}

#[allow(clippy::too_many_arguments)]
fn decode_scan(
    data: &[u8],
    start: usize,
    img: &mut CoefImage,
    sc: &[ScanComp],
    (ss, se, ah, al): (usize, usize, u32, u32),
    dc_t: &[Option<HuffDec>; 4],
    ac_t: &[Option<HuffDec>; 4],
    restart_interval: usize,
) -> Result<usize, Error> {
    let mut r = BitReader::new(data, start);
    let mut pred = vec![0i32; img.components.len()];
    let mut eobrun = 0u32;
    // Liste der Blöcke in Kodierreihenfolge: (Komponente, Blockindex)
    let mut order: Vec<(usize, usize)> = Vec::new();
    let mut mcu_len = 1;
    if sc.len() == 1 {
        let c = &img.components[sc[0].idx];
        let (bw, bh) = img.scan_blocks(c);
        for by in 0..bh {
            for bx in 0..bw {
                order.push((sc[0].idx, by * c.blocks_w + bx));
            }
        }
    } else {
        let (mx, my) = img.mcus();
        mcu_len = sc
            .iter()
            .map(|s| img.components[s.idx].h as usize * img.components[s.idx].v as usize)
            .sum();
        for y in 0..my {
            for x in 0..mx {
                for s in sc {
                    let c = &img.components[s.idx];
                    for v in 0..c.v as usize {
                        for h in 0..c.h as usize {
                            let bx = x * c.h as usize + h;
                            let by = y * c.v as usize + v;
                            order.push((s.idx, by * c.blocks_w + bx));
                        }
                    }
                }
            }
        }
    }
    let tables = |s: &ScanComp, dc: bool| -> Result<&HuffDec, Error> {
        let t = if dc {
            &dc_t[s.td.min(3)]
        } else {
            &ac_t[s.ta.min(3)]
        };
        t.as_ref().ok_or_else(|| bad("missing Huffman table"))
    };
    let scomp_of = |idx: usize| sc.iter().find(|s| s.idx == idx);
    let mut mcu_count = 0usize;
    for (n, &(ci, bi)) in order.iter().enumerate() {
        if n % mcu_len == 0 {
            if restart_interval > 0 && mcu_count > 0 && mcu_count.is_multiple_of(restart_interval) {
                r.restart()?;
                pred.iter_mut().for_each(|p| *p = 0);
                eobrun = 0;
            }
            mcu_count += 1;
        }
        let s = scomp_of(ci).ok_or_else(|| bad("scan component"))?;
        let blk = &mut img.components[ci].blocks[bi];
        if ss == 0 {
            // DC (Baseline: danach AC im selben Block)
            if ah == 0 {
                let t = r.decode(tables(s, true)?)? as u32;
                if t > 11 {
                    return Err(bad("DC category"));
                }
                let diff = extend(r.bits(t), t);
                pred[ci] += diff;
                blk[0] = (pred[ci] << al) as i16;
            } else if r.bit() == 1 {
                blk[0] |= (1i32 << al) as i16;
            }
            if se == 63 {
                // Sequenziell (Baseline): AC-Koeffizienten folgen im selben Block
                {
                    let at = tables(s, false)?;
                    let mut k = 1;
                    while k < 64 {
                        let rs = r.decode(at)?;
                        let (run, size) = ((rs >> 4) as usize, (rs & 15) as u32);
                        if size == 0 {
                            if run == 15 {
                                k += 16;
                                continue;
                            }
                            break;
                        }
                        k += run;
                        if k > 63 {
                            return Err(bad("AC index"));
                        }
                        blk[k] = extend(r.bits(size), size) as i16;
                        k += 1;
                    }
                }
            }
        } else if ah == 0 {
            // AC, erster Durchgang (progressiv)
            if eobrun > 0 {
                eobrun -= 1;
                continue;
            }
            let at = tables(s, false)?;
            let mut k = ss;
            while k <= se {
                let rs = r.decode(at)?;
                let (run, size) = ((rs >> 4) as u32, (rs & 15) as u32);
                if size == 0 {
                    if run < 15 {
                        eobrun = (1 << run) - 1;
                        if run > 0 {
                            eobrun += r.bits(run);
                        }
                        break;
                    }
                    k += 16;
                    continue;
                }
                k += run as usize;
                if k > 63 {
                    return Err(bad("AC index"));
                }
                blk[k] = (extend(r.bits(size), size) << al) as i16;
                k += 1;
            }
        } else {
            // AC, Verfeinerung (progressiv) – wie libjpeg decode_mcu_AC_refine
            let p1 = 1i32 << al;
            let m1 = -1i32 << al;
            let mut k = ss;
            if eobrun == 0 {
                let at = tables(s, false)?;
                while k <= se {
                    let rs = r.decode(at)?;
                    let mut run = (rs >> 4) as i32;
                    let size = rs & 15;
                    let mut val = 0i32;
                    if size != 0 {
                        val = if r.bit() == 1 { p1 } else { m1 };
                    } else if run != 15 {
                        eobrun = 1 << run;
                        if run > 0 {
                            eobrun += r.bits(run as u32);
                        }
                        break;
                    }
                    while k <= se {
                        let coef = blk[k] as i32;
                        if coef != 0 {
                            if r.bit() == 1 && coef & p1 == 0 {
                                blk[k] = (if coef >= 0 { coef + p1 } else { coef + m1 }) as i16;
                            }
                        } else {
                            run -= 1;
                            if run < 0 {
                                break;
                            }
                        }
                        k += 1;
                    }
                    if val != 0 && k <= se {
                        blk[k] = val as i16;
                    }
                    k += 1;
                }
            }
            if eobrun > 0 {
                while k <= se {
                    let coef = blk[k] as i32;
                    if coef != 0 && r.bit() == 1 && coef & p1 == 0 {
                        blk[k] = (if coef >= 0 { coef + p1 } else { coef + m1 }) as i16;
                    }
                    k += 1;
                }
                eobrun -= 1;
            }
        }
    }
    Ok(r.end())
}

// ---------------------------------------------------------------- Schreiben

/// Optimale Huffman-Codelängen (≤ 16) nach Annex K.2 / libjpeg
/// `jpeg_gen_optimal_table`. Liefert (Anzahl je Länge, Symbole nach Länge).
pub(crate) fn optimal_table(freq: &[u32; 256]) -> ([u8; 16], Vec<u8>) {
    let mut f = [0i64; 257];
    for (i, &x) in freq.iter().enumerate() {
        f[i] = x as i64;
    }
    f[256] = 1; // reserviert: kein Code aus lauter Einsen
    let mut codesize = [0usize; 257];
    let mut others = [-1i32; 257];
    loop {
        // zwei kleinste Häufigkeiten > 0 (bei Gleichstand das größere Symbol)
        let (mut c1, mut c2) = (-1i32, -1i32);
        let mut v = i64::MAX;
        for (i, &fi) in f.iter().enumerate() {
            if fi != 0 && fi <= v {
                v = fi;
                c1 = i as i32;
            }
        }
        v = i64::MAX;
        for (i, &fi) in f.iter().enumerate() {
            if fi != 0 && fi <= v && i as i32 != c1 {
                v = fi;
                c2 = i as i32;
            }
        }
        if c2 < 0 {
            break;
        }
        let (c1u, c2u) = (c1 as usize, c2 as usize);
        f[c1u] += f[c2u];
        f[c2u] = 0;
        let mut a = c1u;
        codesize[a] += 1;
        while others[a] >= 0 {
            a = others[a] as usize;
            codesize[a] += 1;
        }
        others[a] = c2;
        let mut b = c2u;
        codesize[b] += 1;
        while others[b] >= 0 {
            b = others[b] as usize;
            codesize[b] += 1;
        }
    }
    let mut bits = [0usize; 33];
    for &cs in codesize.iter() {
        if cs > 0 {
            bits[cs.min(32)] += 1;
        }
    }
    // auf höchstens 16 Bit begrenzen (Annex K.3)
    let mut i = 32;
    while i > 16 {
        while bits[i] > 0 {
            let mut j = i - 2;
            while bits[j] == 0 {
                j -= 1;
            }
            bits[i] -= 2;
            bits[i - 1] += 1;
            bits[j + 1] += 2;
            bits[j] -= 1;
        }
        i -= 1;
    }
    // reservierten Code entfernen
    let mut i = 16;
    while bits[i] == 0 {
        i -= 1;
    }
    bits[i] -= 1;
    let mut counts = [0u8; 16];
    for l in 1..=16 {
        counts[l - 1] = bits[l] as u8;
    }
    let mut vals = Vec::new();
    for l in 1..=32 {
        for (sym, &cs) in codesize.iter().enumerate().take(256) {
            if cs == l {
                vals.push(sym as u8);
            }
        }
    }
    (counts, vals)
}

/// Codes (Länge, Wert) je Symbol aus einer Tabelle.
pub(crate) fn codes_of(counts: &[u8; 16], vals: &[u8]) -> [(u8, u16); 256] {
    let mut out = [(0u8, 0u16); 256];
    let mut code = 0u16;
    let mut k = 0;
    for l in 1..=16u8 {
        for _ in 0..counts[l as usize - 1] {
            if let Some(&v) = vals.get(k) {
                out[v as usize] = (l, code);
            }
            code += 1;
            k += 1;
        }
        code <<= 1;
    }
    out
}

struct BitWriter {
    out: Vec<u8>,
    acc: u32,
    n: u32,
}

impl BitWriter {
    fn put(&mut self, value: u32, len: u32) {
        if len == 0 {
            return;
        }
        self.acc = (self.acc << len) | (value & ((1u32 << len) - 1));
        self.n += len;
        while self.n >= 8 {
            let b = (self.acc >> (self.n - 8)) as u8;
            self.out.push(b);
            if b == 0xFF {
                self.out.push(0);
            }
            self.n -= 8;
        }
        self.acc &= (1u32 << self.n).wrapping_sub(1);
    }
    fn flush(&mut self) {
        if self.n > 0 {
            let pad = 8 - self.n;
            self.put((1 << pad) - 1, pad);
        }
    }
}

pub(crate) fn category(v: i32) -> u32 {
    32 - v.unsigned_abs().leading_zeros()
}

/// Symbole eines Blocks (Baseline) an `emit` geben: (ist_dc, symbol, zusatzbits, länge).
fn block_symbols(blk: &[i16; 64], pred: &mut i32, mut emit: impl FnMut(bool, u8, u32, u32)) {
    let diff = blk[0] as i32 - *pred;
    *pred = blk[0] as i32;
    let s = category(diff);
    let bits = if diff < 0 {
        (diff - 1) as u32
    } else {
        diff as u32
    };
    emit(true, s as u8, bits, s);
    let mut run = 0u8;
    for &c in &blk[1..64] {
        let c = c as i32;
        if c == 0 {
            run += 1;
            continue;
        }
        while run >= 16 {
            emit(false, 0xF0, 0, 0);
            run -= 16;
        }
        let s = category(c);
        let bits = if c < 0 { (c - 1) as u32 } else { c as u32 };
        emit(false, (run << 4) | s as u8, bits, s);
        run = 0;
    }
    if run > 0 {
        emit(false, 0x00, 0, 0);
    }
}

fn segment(out: &mut Vec<u8>, m: u8, body: &[u8]) {
    out.extend_from_slice(&[0xFF, m]);
    out.extend_from_slice(&((body.len() + 2) as u16).to_be_bytes());
    out.extend_from_slice(body);
}

fn has_wide_tables(img: &CoefImage) -> bool {
    img.qtables
        .iter()
        .flatten()
        .any(|t| t.iter().any(|&v| v > 255))
}

/// SOI, Quantisierungstabellen und Bildkopf (`sof` = Marker C0/C1/C2).
fn header(img: &CoefImage, sof_marker: u8) -> Result<Vec<u8>, Error> {
    let mut out = vec![0xFF, 0xD8];
    let mut used: Vec<usize> = img.components.iter().map(|c| c.tq as usize).collect();
    used.sort_unstable();
    used.dedup();
    for &q in &used {
        let t = img.qtables[q].ok_or_else(|| bad("missing quantization table"))?;
        let wide = t.iter().any(|&v| v > 255);
        let mut body = vec![((wide as u8) << 4) | q as u8];
        for v in t {
            if wide {
                body.extend_from_slice(&v.to_be_bytes());
            } else {
                body.push(v as u8);
            }
        }
        segment(&mut out, 0xDB, &body);
    }
    let w = u16::try_from(img.width).map_err(|_| bad("width"))?;
    let h = u16::try_from(img.height).map_err(|_| bad("height"))?;
    let mut sof = vec![8];
    sof.extend_from_slice(&h.to_be_bytes());
    sof.extend_from_slice(&w.to_be_bytes());
    sof.push(img.components.len() as u8);
    for c in &img.components {
        sof.extend_from_slice(&[c.id, (c.h << 4) | c.v, c.tq]);
    }
    segment(&mut out, sof_marker, &sof);
    Ok(out)
}

/// Blöcke in der Reihenfolge eines verschachtelten Scans über alle Komponenten
/// (bei einer Komponente: zeilenweise).
fn interleaved_order(img: &CoefImage) -> Vec<(usize, usize)> {
    let mut order = Vec::new();
    if img.components.len() == 1 {
        let c = &img.components[0];
        for by in 0..c.blocks_h {
            for bx in 0..c.blocks_w {
                order.push((0, by * c.blocks_w + bx));
            }
        }
        return order;
    }
    let (mx, my) = img.mcus();
    for y in 0..my {
        for x in 0..mx {
            for (ci, c) in img.components.iter().enumerate() {
                for v in 0..c.v as usize {
                    for h in 0..c.h as usize {
                        order.push((
                            ci,
                            (y * c.v as usize + v) * c.blocks_w + x * c.h as usize + h,
                        ));
                    }
                }
            }
        }
    }
    order
}

/// Schreibt die Koeffizienten als Baseline-JPEG mit optimierten
/// Huffman-Tabellen (ohne APP-Segmente; Metadaten setzt der Aufrufer ein).
pub fn encode_baseline(img: &CoefImage) -> Result<Vec<u8>, Error> {
    let nc = img.components.len();
    // Tabelle 0: erste Komponente (Helligkeit), Tabelle 1: Farbe
    let table_of = |ci: usize| usize::from(ci > 0);
    let ntab = if nc > 1 { 2 } else { 1 };
    // Reihenfolge wie beim Dekodieren eines verschachtelten Scans
    let order = interleaved_order(img);
    // 1. Durchgang: Häufigkeiten, in Abschnitten parallel. Der DC-Vorhersagewert
    // am Anfang jedes Abschnitts ist einfach der DC des vorigen Blocks derselben
    // Komponente; Summen ganzer Zahlen – Ergebnis unabhängig von der Aufteilung.
    const CHUNK: usize = 4096;
    let mut starts = Vec::with_capacity(order.len() / CHUNK + 1);
    let mut pred = vec![0i32; nc];
    for (k, &(ci, bi)) in order.iter().enumerate() {
        if k % CHUNK == 0 {
            starts.push(pred.clone());
        }
        pred[ci] = img.components[ci].blocks[bi][0] as i32;
    }
    let (dc_freq, ac_freq) = order
        .par_chunks(CHUNK)
        .zip(starts)
        .map(|(chunk, mut pred)| {
            let mut dc = [[0u32; 256]; 2];
            let mut ac = [[0u32; 256]; 2];
            for &(ci, bi) in chunk {
                let t = table_of(ci);
                block_symbols(
                    &img.components[ci].blocks[bi],
                    &mut pred[ci],
                    |is_dc, sym, _, _| {
                        if is_dc {
                            dc[t][sym as usize] += 1;
                        } else {
                            ac[t][sym as usize] += 1;
                        }
                    },
                );
            }
            (dc, ac)
        })
        .reduce(
            || ([[0u32; 256]; 2], [[0u32; 256]; 2]),
            |(mut a, mut b), (c, d)| {
                for t in 0..2 {
                    for k in 0..256 {
                        a[t][k] += c[t][k];
                        b[t][k] += d[t][k];
                    }
                }
                (a, b)
            },
        );
    let dc_tabs: Vec<([u8; 16], Vec<u8>)> = (0..ntab).map(|t| optimal_table(&dc_freq[t])).collect();
    let ac_tabs: Vec<([u8; 16], Vec<u8>)> = (0..ntab).map(|t| optimal_table(&ac_freq[t])).collect();
    let any_wide = has_wide_tables(img);
    let mut out = header(img, if any_wide { 0xC1 } else { 0xC0 })?;
    let mut dht = Vec::new();
    for (t, (counts, vals)) in dc_tabs.iter().enumerate() {
        dht.push(t as u8);
        dht.extend_from_slice(counts);
        dht.extend_from_slice(vals);
    }
    for (t, (counts, vals)) in ac_tabs.iter().enumerate() {
        dht.push(0x10 | t as u8);
        dht.extend_from_slice(counts);
        dht.extend_from_slice(vals);
    }
    segment(&mut out, 0xC4, &dht);
    let mut sos = vec![nc as u8];
    for (ci, c) in img.components.iter().enumerate() {
        let t = table_of(ci) as u8;
        sos.extend_from_slice(&[c.id, (t << 4) | t]);
    }
    sos.extend_from_slice(&[0, 63, 0]);
    segment(&mut out, 0xDA, &sos);
    // 2. Durchgang: Daten
    let dc_codes: Vec<_> = dc_tabs.iter().map(|(c, v)| codes_of(c, v)).collect();
    let ac_codes: Vec<_> = ac_tabs.iter().map(|(c, v)| codes_of(c, v)).collect();
    let mut bw = BitWriter { out, acc: 0, n: 0 };
    let mut pred = vec![0i32; nc];
    for &(ci, bi) in &order {
        let t = table_of(ci);
        block_symbols(
            &img.components[ci].blocks[bi],
            &mut pred[ci],
            |dc, sym, bits, len| {
                let (l, code) = if dc {
                    dc_codes[t][sym as usize]
                } else {
                    ac_codes[t][sym as usize]
                };
                bw.put(code as u32, l as u32);
                bw.put(bits, len);
            },
        );
    }
    bw.flush();
    let mut out = bw.out;
    out.extend_from_slice(&[0xFF, 0xD9]);
    Ok(out)
}

// ------------------------------------------------------------ progressiv

/// Ein Scan der progressiven Kodierung (T.81 G.1.1).
#[derive(Debug, Clone, Copy)]
struct Scan {
    /// Komponenten (Indizes); AC-Scans haben genau eine.
    comps: &'static [usize],
    ss: u8,
    se: u8,
    ah: u8,
    al: u8,
}

/// Scan-Folge wie libjpeg `jpeg_simple_progression` (auch `jpegtran
/// -progressive`): DC mit 1 Bit Vorlauf, frühe Helligkeits-Frequenzen zuerst,
/// dann Farbe, Rest, schließlich die Verfeinerungen.
fn scan_script(nc: usize) -> Vec<Scan> {
    let sc = |comps, ss, se, ah, al| Scan {
        comps,
        ss,
        se,
        ah,
        al,
    };
    if nc == 3 {
        vec![
            sc(&[0, 1, 2], 0, 0, 0, 1),
            sc(&[0], 1, 5, 0, 2),
            sc(&[2], 1, 63, 0, 1),
            sc(&[1], 1, 63, 0, 1),
            sc(&[0], 6, 63, 0, 2),
            sc(&[0], 1, 63, 2, 1),
            sc(&[0, 1, 2], 0, 0, 1, 0),
            sc(&[2], 1, 63, 1, 0),
            sc(&[1], 1, 63, 1, 0),
            sc(&[0], 1, 63, 1, 0),
        ]
    } else {
        vec![
            sc(&[0], 0, 0, 0, 1),
            sc(&[0], 1, 5, 0, 2),
            sc(&[0], 6, 63, 0, 2),
            sc(&[0], 1, 63, 2, 1),
            sc(&[0], 0, 0, 1, 0),
            sc(&[0], 1, 63, 1, 0),
        ]
    }
}

/// Ereignis eines Scans: Huffman-Symbol (Tabelle, Symbol) oder rohe Bits.
#[derive(Debug, Clone, Copy)]
enum Ev {
    Sym(usize, u8),
    Bits(u32, u32),
}

/// Höchste Zahl gepufferter Korrekturbits (libjpeg `MAX_CORR_BITS`).
const MAX_CORR_BITS: usize = 1000;

/// Laufende EOB-Folge mit ihren aufgeschobenen Korrekturbits ausgeben.
fn flush_eobrun(eobrun: &mut u32, corr: &mut Vec<u8>, t: usize, out: &mut impl FnMut(Ev)) {
    if *eobrun == 0 {
        return;
    }
    let nb = category(*eobrun as i32) - 1;
    out(Ev::Sym(t, (nb << 4) as u8));
    out(Ev::Bits(*eobrun, nb));
    *eobrun = 0;
    for b in corr.drain(..) {
        out(Ev::Bits(b as u32, 1));
    }
}

/// Alle Ereignisse eines Scans in Dekodierreihenfolge (G.1.2).
fn scan_events(img: &CoefImage, scan: &Scan, mut out: impl FnMut(Ev)) {
    let table_of = |ci: usize| usize::from(ci > 0);
    // Blockfolge
    let order: Vec<(usize, usize)> = if scan.comps.len() > 1 {
        interleaved_order(img)
    } else {
        let ci = scan.comps[0];
        let c = &img.components[ci];
        let (xi, yi) = img.scan_blocks(c);
        (0..yi)
            .flat_map(|by| (0..xi).map(move |bx| (ci, by * c.blocks_w + bx)))
            .collect()
    };
    let al = scan.al as u32;
    if scan.ss == 0 {
        let mut pred = vec![0i32; img.components.len()];
        for (ci, bi) in order {
            let v = img.components[ci].blocks[bi][0] as i32 >> al;
            if scan.ah == 0 {
                let diff = v - pred[ci];
                pred[ci] = v;
                let s = category(diff);
                out(Ev::Sym(table_of(ci), s as u8));
                let bits = if diff < 0 {
                    (diff - 1) as u32
                } else {
                    diff as u32
                };
                out(Ev::Bits(bits, s));
            } else {
                out(Ev::Bits((v & 1) as u32, 1));
            }
        }
        return;
    }
    let t = table_of(scan.comps[0]);
    let (ss, se) = (scan.ss as usize, scan.se as usize);
    let mut eobrun = 0u32;
    let mut corr: Vec<u8> = Vec::new();
    if scan.ah == 0 {
        for (ci, bi) in order {
            let blk = &img.components[ci].blocks[bi];
            let mut r = 0u8;
            for &c in &blk[ss..=se] {
                let c = c as i32;
                let (mag, bits) = if c < 0 {
                    let m = (-c) >> al;
                    (m, !m as u32)
                } else {
                    let m = c >> al;
                    (m, m as u32)
                };
                if mag == 0 {
                    r += 1;
                    continue;
                }
                flush_eobrun(&mut eobrun, &mut corr, t, &mut out);
                while r > 15 {
                    out(Ev::Sym(t, 0xF0));
                    r -= 16;
                }
                let s = category(mag);
                out(Ev::Sym(t, (r << 4) | s as u8));
                out(Ev::Bits(bits, s));
                r = 0;
            }
            if r > 0 {
                eobrun += 1;
                if eobrun == 0x7FFF {
                    flush_eobrun(&mut eobrun, &mut corr, t, &mut out);
                }
            }
        }
    } else {
        // Verfeinerung (G.1.2.3), wie libjpeg encode_mcu_AC_refine
        let mut abs = [0i32; 64];
        let mut br: Vec<u8> = Vec::with_capacity(64);
        for (ci, bi) in order {
            let blk = &img.components[ci].blocks[bi];
            let mut eob = 0;
            for k in ss..=se {
                abs[k] = (blk[k] as i32).abs() >> al;
                if abs[k] == 1 {
                    eob = k;
                }
            }
            let mut r = 0u8;
            br.clear();
            for k in ss..=se {
                let a = abs[k];
                if a == 0 {
                    r += 1;
                    continue;
                }
                while r > 15 && k <= eob {
                    flush_eobrun(&mut eobrun, &mut corr, t, &mut out);
                    out(Ev::Sym(t, 0xF0));
                    r -= 16;
                    for b in br.drain(..) {
                        out(Ev::Bits(b as u32, 1));
                    }
                }
                if a > 1 {
                    // schon früher von null verschieden: nur Korrekturbit
                    br.push((a & 1) as u8);
                    continue;
                }
                flush_eobrun(&mut eobrun, &mut corr, t, &mut out);
                out(Ev::Sym(t, (r << 4) | 1));
                out(Ev::Bits(u32::from(blk[k] >= 0), 1));
                for b in br.drain(..) {
                    out(Ev::Bits(b as u32, 1));
                }
                r = 0;
            }
            if r > 0 || !br.is_empty() {
                eobrun += 1;
                corr.append(&mut br);
                if eobrun == 0x7FFF || corr.len() > MAX_CORR_BITS - 64 + 1 {
                    flush_eobrun(&mut eobrun, &mut corr, t, &mut out);
                }
            }
        }
    }
    flush_eobrun(&mut eobrun, &mut corr, t, &mut out);
}

/// Schreibt die Koeffizienten als progressives JPEG (SOF2) mit je Scan
/// optimierten Huffman-Tabellen – gleiche Koeffizienten, also pixelidentisch
/// zur Baseline-Fassung, meist einige Prozent kleiner. Bei 16-Bit-
/// Quantisierungstabellen (nur sequenziell erlaubt) Baseline/SOF1.
pub fn encode_progressive(img: &CoefImage) -> Result<Vec<u8>, Error> {
    let nc = img.components.len();
    if has_wide_tables(img) || !(nc == 1 || nc == 3) {
        return encode_baseline(img);
    }
    let mut out = header(img, 0xC2)?;
    // Die Scans sind voneinander unabhängig (eigene Tabellen, eigener
    // Bitstrom): parallel erzeugen, in fester Reihenfolge anhängen.
    let parts: Vec<Vec<u8>> = scan_script(nc)
        .par_iter()
        .map(|scan| progressive_scan(img, scan))
        .collect();
    for p in parts {
        out.extend_from_slice(&p);
    }
    out.extend_from_slice(&[0xFF, 0xD9]);
    Ok(out)
}

/// Ein Scan der progressiven Kodierung: DHT (falls nötig), SOS und Daten.
fn progressive_scan(img: &CoefImage, scan: &Scan) -> Vec<u8> {
    let mut out = Vec::new();
    let class = u8::from(scan.ss > 0);
    let huffman = !(scan.ss == 0 && scan.ah > 0);
    let mut codes: [Option<[(u8, u16); 256]>; 2] = [None, None];
    if huffman {
        let mut freq = [[0u32; 256]; 2];
        let mut used = [false; 2];
        scan_events(img, scan, |e| {
            if let Ev::Sym(t, s) = e {
                freq[t][s as usize] += 1;
                used[t] = true;
            }
        });
        let mut dht = Vec::new();
        for t in 0..2 {
            if used[t] {
                let (counts, vals) = optimal_table(&freq[t]);
                dht.push((class << 4) | t as u8);
                dht.extend_from_slice(&counts);
                dht.extend_from_slice(&vals);
                codes[t] = Some(codes_of(&counts, &vals));
            }
        }
        if !dht.is_empty() {
            segment(&mut out, 0xC4, &dht);
        }
    }
    let mut sos = vec![scan.comps.len() as u8];
    for &ci in scan.comps {
        let t = u8::from(ci > 0);
        sos.extend_from_slice(&[img.components[ci].id, (t << 4) | t]);
    }
    sos.extend_from_slice(&[scan.ss, scan.se, (scan.ah << 4) | scan.al]);
    segment(&mut out, 0xDA, &sos);
    let mut bw = BitWriter { out, acc: 0, n: 0 };
    scan_events(img, scan, |e| match e {
        Ev::Sym(t, s) => {
            if let Some(c) = &codes[t] {
                let (l, code) = c[s as usize];
                bw.put(code as u32, l as u32);
            }
        }
        Ev::Bits(v, n) => bw.put(v, n),
    });
    bw.flush();
    bw.out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EncodeParams, Sampling, encode};
    use tiu_compressed_jpg_core::{Image8, TableSet};

    fn sample(w: usize, h: usize) -> Image8 {
        let mut s = 9u32;
        let mut d = Vec::with_capacity(w * h * 3);
        for y in 0..h {
            for x in 0..w {
                s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let n = (s >> 27) as usize;
                d.extend_from_slice(&[
                    ((x * 3 + n) % 256) as u8,
                    ((y * 2 + n) % 256) as u8,
                    ((x + y) % 256) as u8,
                ]);
            }
        }
        Image8::new(w, h, 3, d).unwrap()
    }

    fn pixels(jpeg: &[u8]) -> Vec<u8> {
        let mut d = jpeg_decoder::Decoder::new(std::io::Cursor::new(jpeg));
        d.decode().unwrap()
    }

    #[test]
    fn optimal_table_is_valid_prefix_code() {
        let mut f = [0u32; 256];
        for (i, x) in f.iter_mut().enumerate().take(40) {
            *x = 1 + (i as u32 * 7919) % 1000;
        }
        let (counts, vals) = optimal_table(&f);
        assert_eq!(counts.iter().map(|&c| c as usize).sum::<usize>(), 40);
        assert_eq!(vals.len(), 40);
        // Kraft-Ungleichung, strikt (Code aus lauter Einsen frei)
        let kraft: f64 = (1..=16)
            .map(|l| counts[l - 1] as f64 / (1u32 << l) as f64)
            .sum();
        assert!(kraft < 1.0);
    }

    #[test]
    fn repack_is_pixel_identical_for_all_samplings_and_progressive() {
        for (w, h) in [(37, 21), (128, 96), (17, 33)] {
            for s in [Sampling::S444, Sampling::S422, Sampling::S420] {
                for progressive in [false, true] {
                    let p = EncodeParams {
                        scale_milli: 300,
                        chroma_scale_milli: 450,
                        tables: TableSet::AnnexK,
                        sampling: s,
                        progressive,
                    };
                    let orig = encode(&sample(w, h), &p).unwrap();
                    let ci = decode(&orig).unwrap();
                    let repacked = encode_baseline(&ci).unwrap();
                    assert_eq!(
                        pixels(&orig),
                        pixels(&repacked),
                        "{w}x{h} {s:?} progressive={progressive}"
                    );
                    // erneut lesen ergibt dieselben Koeffizienten
                    assert_eq!(decode(&repacked).unwrap(), ci);
                }
            }
        }
    }

    #[test]
    fn grayscale_repack() {
        let img = sample(50, 40).to_gray();
        let p = EncodeParams {
            scale_milli: 200,
            chroma_scale_milli: 200,
            tables: TableSet::Robidoux,
            sampling: Sampling::S444,
            progressive: true,
        };
        let orig = encode(&img, &p).unwrap();
        let repacked = encode_baseline(&decode(&orig).unwrap()).unwrap();
        assert_eq!(pixels(&orig), pixels(&repacked));
    }

    #[test]
    fn progressive_repack_is_pixel_identical() {
        for (w, h) in [(37, 21), (128, 96), (17, 33), (300, 200)] {
            for s in [Sampling::S444, Sampling::S422, Sampling::S420] {
                for progressive in [false, true] {
                    // grob und fein quantisiert: viele bzw. kaum EOB-Läufe
                    for scale in [120, 900] {
                        let p = EncodeParams {
                            scale_milli: scale,
                            chroma_scale_milli: scale,
                            tables: TableSet::AnnexK,
                            sampling: s,
                            progressive,
                        };
                        let orig = encode(&sample(w, h), &p).unwrap();
                        let ci = decode(&orig).unwrap();
                        let prog = encode_progressive(&ci).unwrap();
                        assert_eq!(&prog[..2], &[0xFF, 0xD8]);
                        assert_eq!(
                            pixels(&orig),
                            pixels(&prog),
                            "{w}x{h} {s:?} progressive={progressive} scale={scale}"
                        );
                        // stabil: erneut gelesen und geschrieben ergibt dieselben Bytes
                        let again = encode_progressive(&decode(&prog).unwrap()).unwrap();
                        assert_eq!(again, prog);
                    }
                }
            }
        }
    }

    #[test]
    fn progressive_grayscale_and_long_eob_runs() {
        // großes, fast leeres Bild: EOB-Läufe über die Grenze 0x7FFF hinaus
        let img = Image8::new(2400, 1800, 1, vec![128; 2400 * 1800]).unwrap();
        let p = EncodeParams {
            scale_milli: 500,
            chroma_scale_milli: 500,
            tables: TableSet::AnnexK,
            sampling: Sampling::S444,
            progressive: false,
        };
        let orig = encode(&img, &p).unwrap();
        let prog = encode_progressive(&decode(&orig).unwrap()).unwrap();
        assert_eq!(pixels(&orig), pixels(&prog));
        let gray = sample(50, 40).to_gray();
        let orig = encode(&gray, &p).unwrap();
        let prog = encode_progressive(&decode(&orig).unwrap()).unwrap();
        assert_eq!(pixels(&orig), pixels(&prog));
    }
}
