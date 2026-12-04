//! Ampel für die Qualitätskontrolle (GUI, Bericht): grün = in Ordnung,
//! gelb = grenzwertig, rot = Warnung.
//!
//! Farbabweichung: ΔE 2000, 99 % der 8×8-Blöcke. ΔE ≈ 1 ist im direkten
//! Vergleich gerade erkennbar, ab ≈ 2,3 gilt eine Abweichung als merklich
//! (JND). Unser Farb-Wächter hält `standard` bei ≤ 1,2.
//!
//! PSNR der Helligkeit: reines Pixelmaß. Es zählt auch Änderungen im
//! Bildrauschen, die man nicht sieht – verrauschte Fotos liegen daher
//! niedriger als glatte, ohne schlechter auszusehen (Referenz-Optimierer: 35–51 dB auf
//! dem Testkorpus). Die Grenzen sind entsprechend großzügig.

/// Bewertung eines Messwerts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rating {
    Good,
    Borderline,
    Warning,
}

/// Grenzen ΔE (99 % der Blöcke): bis hier grün, bis hier gelb, darüber rot.
pub const COLOR_GOOD: f64 = 1.5;
pub const COLOR_BORDERLINE: f64 = 2.3;
/// Grenzen PSNR (dB): ab hier grün, ab hier gelb, darunter rot.
pub const PSNR_GOOD: f64 = 36.0;
pub const PSNR_BORDERLINE: f64 = 32.0;

pub fn rate_color(p99: f64) -> Rating {
    if p99 <= COLOR_GOOD {
        Rating::Good
    } else if p99 <= COLOR_BORDERLINE {
        Rating::Borderline
    } else {
        Rating::Warning
    }
}

pub fn rate_psnr(db: f64) -> Rating {
    if db >= PSNR_GOOD {
        Rating::Good
    } else if db >= PSNR_BORDERLINE {
        Rating::Borderline
    } else {
        Rating::Warning
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boundaries() {
        assert_eq!(rate_color(1.13), Rating::Good);
        assert_eq!(rate_color(2.0), Rating::Borderline);
        assert_eq!(rate_color(3.0), Rating::Warning);
        assert_eq!(rate_psnr(40.0), Rating::Good);
        assert_eq!(rate_psnr(34.0), Rating::Borderline);
        assert_eq!(rate_psnr(30.0), Rating::Warning);
    }
}
