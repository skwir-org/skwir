# ADR-174: Pictures the system decodes are read by the system's decoder

Status: accepted 2026-12-20, on the user's answer (asked about issue 51,
"no HEIF helper" for an AVIF on a Mac: "at least 1 and 2 (ImageIO), and
any additional robust additions"). Built that night: the preview's
fallback on every system, and the helper's backends. On GitHub's Mac
runner (2026-12-21) ImageIO, isolated as Skwir runs it, passed the
helper's tests, HEIC and AVIF, and Quick Look drew a HEIC; WIC is tried
on a PNG alone, under Wine and on the Windows runner
(`docs/STATUS-LOG.md`). Amends ADR-148 (decision 3: "Windows and macOS keep the
thumbnailer's picture until their own decoders (WIC, ImageIO) are
asked").

## Context

- **A HEIC or an AVIF on a Mac showed an error in the preview**:
  "Format error decoding `HEIF`: no HEIF helper", in an archive and out
  of one alike (reproduced on Linux, the helper named away and
  ImageMagick off). The grid showed the file's thumbnail, Quick Look's
  (`system_thumbs`, ADR-041), so the picture seemed to work once
  extracted. The preview's provider for the pictures Skwir does not
  decode (`Pictures`, the `thumbnails` plugin) asked the desktop's
  `.thumbnailer` files, which a Mac and Windows have none of, and
  `ImageMagick`, never the system's thumbnails: with no `ImageMagick`
  isolated, nothing accepted it, and the generic decoder answered.
- **ADR-148's helper links libheif**, the system's on Linux. A Mac's or
  Windows' package would carry libheif, libde265 and an AV1 decoder of
  its own, LGPL notices, security updates and a larger download with
  them, for formats both systems decode themselves: ImageIO reads HEIC
  since macOS 10.13 and AVIF since 13; WIC reads both with Microsoft's
  HEIF, HEVC and AV1 extensions (the first and last free, HEVC's paid
  unless the machine came with it). Principle 4 ("Harness the
  environment") says use them.
- **Quick Look's picture is a thumbnail**: bounded (1024 pixels for the
  preview's size), never sharper. Zoom, a region past the bound, what is
  read ahead (ADR-146) need a decoder that takes a size.

## Decision

1. **The preview asks the system's thumbnail** of a picture Skwir reads
   no other way (`Pictures`), on macOS (Quick Look) and Windows (the
   shell's `IShellItemImageFactory`), where a Linux desktop's
   `.thumbnailer` files are asked: after them, before `ImageMagick`, as
   the grid's providers are ordered. Its picture is kept in Skwir's
   cache as any of the preview's thumbnails is. An archive's member is
   handed by its path as any file. Quick Look's answer is a picture or
   none: none (unless cancelled) leaves it to `ImageMagick`, and with
   neither the preview says that nothing draws it. A HEIC or an AVIF
   where the helper reads none, a Photoshop file, a 3D model Quick Look
   draws are previewed so.
2. **The HEIF helper decodes with the system's decoder** on macOS
   (ImageIO) and Windows (WIC), libheif's on Linux, one program and one
   protocol (`skwir-heif-worker`'s `size`, `decode`, `region`,
   `thumbnail`), so what Skwir asks, how it is bounded, turned and kept,
   the preview, zoom, a region and the grid's thumbnails from the one a
   file carries, are the same on every system. It is a helper, not
   ImageIO or WIC called in Skwir's process: a decoder of untrusted
   files that crashes ends a run, not the window (ADR-148's reason), and
   on a Mac it runs in `sandbox-exec` as the others do. Differences,
   each said in its module (`imageio.rs`, `wic.rs`):
   - The Orientation the system reads (ImageIO's property, WIC's
     `System.Photo.Orientation`) is applied by the helper, as libheif's
     helper turns a tiled region (`Turn::of_orientation`).
   - A region is cut from the whole (ImageIO), or copied alone from the
     frame (WIC's `CopyPixels`), and 0 tiles said.
   - The bound (`most`) is asked of the size the system says before
     anything is decoded, as shown and as stored: ImageIO and WIC say no
     size before a crop (`clap`), so the stored bound is libheif's alone.
   - ImageIO's pixels are drawn into 8-bit sRGB by Core Graphics (a
     photo in Display P3 converted as the system shows it); WIC's and
     libheif's are as stored.
   The Mac's and Windows' packages carry the helper; it links no library
   of a licence of its own (`objc2-image-io`: Zlib, Apache-2.0 or
   MIT; `windows`: MIT or Apache-2.0).
3. **A type is read where a picture of it decodes**, not where the
   helper starts: `heif::probe` asks the helper, as Skwir runs it (its
   sandbox included), to decode a small picture of each family it
   carries (a HEIC; an AVIF), and `heif::reads` counts a family's types
   as read only where it did. Fedora's libheif without HEVC, a Mac
   before macOS 13 (no AVIF), a Windows without Microsoft's extensions,
   a sandbox that keeps a decoder from what it needs: each family not
   decoded goes to the fallbacks, the system's thumbnail first
   (decision 1), rather than to an error. Asked once a run, on a worker,
   as the probe was, as nothing asks (no caller's turn or token), and
   kept a family each: a thumbnail's failure is kept with its own
   family's answer, so a Windows given HEVC asks its HEICs again.
4. **A picture the panel failed to decode is drawn as one it does not**:
   a sample decoded proves the decoder reached, not every photo (a
   full-size HEIC may take a path the sample did not, a hardware decoder
   the sandbox keeps from it). Where the panel's own decode of a picture
   ends in an error, the providers that draw pictures Skwir does not
   decode are asked to draw it (`PreviewProvider::draws_instead`,
   `Previews::instead_of_own`: Quick Look, the shell, a thumbnailer,
   `ImageMagick`), and the failure is said only where none draws it. A
   JPEG XL its decoder does not read is drawn so too.

## Alternatives

- **Quick Look alone** (decision 1 without 2): the small change, but a
  picture of 1024 pixels, never sharper, never read ahead, and HEIC is
  an iPhone's photo: the format most Mac users have most of.
- **libheif carried in the Mac's and Windows' packages**: ADR-148's code
  as it is, but two more native libraries built and updated for each
  system, decoders the system has already, notices and size.
- **ImageIO or WIC in Skwir's process**: no helper's start, but a
  decoder's crash takes the window, and no sandbox.
- **The system's types beyond HEIF and AVIF** (JPEG 2000, a raw file
  ImageIO develops, Photoshop's composite) read at full size by the same
  helper: left for later; each would need its signature taught to
  `image`, as HEIF's brands are, and a family's sample. The system's
  thumbnail previews them meanwhile (decision 1).

## Consequences

- On a Mac a HEIC or an AVIF previews, zooms and reads ahead as a JPEG
  does, by Apple's decoders; on Windows likewise where the extensions
  are installed, else as the shell draws it.
- Each run of the helper decodes the whole picture on macOS and Windows
  for a region past the bound: ImageIO and WIC decode an iPhone's tiles
  as one (WIC's `CopyPixels` may decode less, as its decoder chooses).
- The start of a run asks the helper twice more (a picture of each
  family, some 20 ms each), on a worker, once.
- A HEIC that libheif bounds by its stored size before its crop is
  bounded on a Mac and Windows by what it shows: what the system's
  decoder reads besides is its own.
- Only a real Mac settles what the runners cannot: GitHub's are virtual
  machines that decode HEVC in software, while on Apple silicon a
  full-size iPhone HEIC (4032 × 3024, tiled) may go to the hardware
  decoder, which the sandbox's profile (no IOKit, no media services)
  may refuse. Where it does, decision 4 shows Quick Look's picture, not
  an error; a family the samples decoded but real photos do not would
  then lose zoom and reading ahead, to be found on one.
- WIC is tried on a PNG, under Wine and on GitHub's runner, never on a
  HEIC (neither has the extensions). Two things wait for a
  Windows with the extensions: whether Microsoft's HEIF decoder hands
  its pixels already turned (the helper would turn them twice), and
  whether its native format is 32bppBGRA for every HEIC (`has_alpha`
  would say each has alpha, drawn the same but kept as RGBA).
