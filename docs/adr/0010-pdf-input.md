# ADR-0010: PDF pages as input, rendered with hayro

Status: accepted (dependency approved by the owner, 2026-12-04)

Each PDF becomes `TIU Compressed JPG/<name>/<name>_NN.jpg`, one JPEG per page, run through the normal quality search. The folder is built as `*.part` and renamed when all pages are done.

**Renderer:** `hayro` (MIT/Apache, pure Rust). Rejected: PDFium and MuPDF (C/C++, MuPDF AGPL), the macOS system renderer (macOS only, `unsafe`), extracting embedded images only (fails on text and graphics), an own renderer.

**Resolution:** as in the original. Pages consisting of images take the resolution of the finest large image (masks included); a full-page image gives exactly its pixel size. Visible text raises this to at least 300 dpi; pages without large images use 300 dpi. Limit 100 megapixels. The value is written as JFIF density.

**Decoder bug:** hayro decodes embedded JPEGs with zune-jpeg 0.5.15, which breaks baseline JPEGs with subsampled color in separate scans (our sibling Compressed PDF writes such files). `pdf_jpeg` re-packs them losslessly with our coefficient transcoder and appends them to the PDF in memory as an incremental update. Not covered: encrypted PDFs, JPEGs behind a second filter. zune-jpeg 0.5.16-rc3 fixes the bug but cannot be selected while `tiff` and `hayro` require `0.5`; remove the workaround once 0.5.16 is released.

**Known limits:** password-protected PDFs, some blending and knockout features. Byte-identical output across platforms is not verified for PDF input (the rasterizer uses SIMD).
