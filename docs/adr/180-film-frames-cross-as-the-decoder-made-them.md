# ADR-180: A film's frames cross as the decoder made them

Status: accepted 2026-12-29, its author's (the user's word of 2026-12-28:
new ADRs accepted by their author, reviewed by the user after; the
choice to try zero-copy frames for 0.12.0, and to stop where the gain is
not there, is the user's of 2026-12-28, from issue 71 by tstmax67).

## Context

- **Issue 71** asks for frames decoded by the GPU and drawn from the
  GPU, with today's way as the fallback, to spend less CPU.
- **The decoder is already GStreamer's choice**, by its ranks
  (`docs/invariants/media.md`, "Decoder choice"): where a hardware
  decoder is installed and ranked first (VA-API, NVDEC), it decodes.
- **What happens after the decoder is the cost.** The worker asks for
  BGRA, so playsink converts every frame on the CPU, reading it out of
  the GPU's memory where a hardware decoder made it, and the window
  uploads 4 bytes a pixel to a new atlas texture for each frame.
  Measured on the reference machine (Intel iGPU with VA-API, an NVIDIA
  eGPU with NVDEC), 1080p at 30 fps, H.264 High:

  | Decoder | Worker alone (`check.py`) | Whole app: window, worker |
  | --- | ---: | ---: |
  | software (`avdec_h264`) | 69 % of a core | 25 %, 46 % |
  | Intel VA-API | 62 %, at 25 fps: it cannot keep up | 28 %, 46 % |
  | NVIDIA NVDEC | 71 % | 26 %, 49 % |

  A hardware decoder saved nothing: three quarters of a core whatever
  decodes. The same worker asking for NV12, what decoders make, and
  converting nothing: software 59 %, VA-API 34 % (at 30 fps), NVDEC
  26 %.
- **True zero-copy** (the decoder's GPU memory handed to the window and
  drawn from it) means, on each system, a handle carried across the
  helper's process (a dmabuf's file descriptor, an IOSurface's port, a
  Direct3D shared handle), imported by the renderer's own API under
  wgpu (Vulkan's external memory with DRM format modifiers, a Metal
  texture from an IOSurface, a D3D11 shared texture), negotiated with
  GStreamer's memory types, with a fallback for every combination that
  refuses. What it saves beyond NV12 is a copy of 1.5 bytes a pixel.

## Decision

1. **The worker hands over NV12 where the window draws it** (8-bit
   4:2:0: the luma plane, then the chroma's two samples interleaved, at
   most `MAX_SIDE` a side), else BGRA as before. A window says what it
   draws (`Window::draws_planar_images`, kept by the shell as
   `media_accepts`); the player is opened with it
   (`PreviewProvider::open_media`'s `media::Accepts`), and the worker is
   told at its start (`media::PLANAR_VARIABLE`): its sink then takes NV12
   or BGRA, and the converter playsink adds picks the one that loses
   least: NV12 from what decoders make in 4:2:0 (and from 10-bit, 4:2:2
   or 4:4:4, converted as they were into BGRA), BGRA from a film with an
   alpha channel. Each frame says how it lies (`Reply::Frame`'s
   `layout`, BGRA from a worker that does not say: one of a build
   before, which finds the slot by the name it always had).
2. **A frame carries its colours**: the matrix (BT.601, BT.709,
   BT.2020) and the range (limited or full) the stream says, which the
   window converts with. The transfer function and the primaries are
   not used, as before (a film in HDR is shown as SDR).
3. **gpui draws a planar image wherever it draws an image**
   (`RenderImage::planar`, through `img` and `paint_image`; patch 0123):
   a primitive of its own, two textures (the luma, R8; the chroma, RG8)
   the renderer keeps while the image is drawn, then up to a second, two
   images' at most, for the next image of their size (a film's next
   frame). A frame that draws no planar image lets go of them all; a
   film paused in a window that draws nothing more keeps them until its
   next frame, no timer waking the window for them. The shader converts
   to RGB, both planes sampled bilinearly, the chroma sited as 4:2:0
   video has it. Built on wgpu (Linux, on Vulkan and on GL). Direct3D 11
   (Windows) and Metal (macOS) do not draw it yet: their windows say so,
   and their films keep BGRA (`not_yet` in `docs/PORTING.md`), their
   cost unchanged.
4. **True zero-copy is not built.** Weighed once NV12 was measured in
   the whole app (below): what it would still save is a copy of 1.5
   bytes a pixel out of the decoder's memory, through the slot and into
   a texture, a part of what remains, against an import of the GPU's
   memory on each system under wgpu, a negotiation of GStreamer's memory
   types, and a fallback for each refusal. Not for 0.12.0; it stays in
   `docs/PLAN.md`'s "What is left", to be measured part by part (how
   much of the window's and the worker's share is that copy) before it
   is built.

## Measured after

The same clip and machine, the release build, `tools/media/check.py`
(`--planar`) for the worker, and the whole app (`skwir view`, autoplay,
on a headless Sway drawing on the Intel GPU through Vulkan; CPU over
10 s):

| Decoder | Worker alone, BGRA → NV12 | Whole app, window and worker: before → after |
| --- | ---: | ---: |
| software (`avdec_h264`) | 70 % → 59 % | 25 %, 46 % → 12 %, 48 % |
| Intel VA-API | 64 % at 25 fps → 30 % at 30 fps | 28 %, 46 % → 13 %, 19 % |
| NVIDIA NVDEC | 73 % → 23 % | 26 %, 49 % → 12 %, 17 % |

The window's share halves whatever decodes; with a hardware decoder the
worker's falls to a third, and VA-API keeps up. The colours drawn match
BGRA's to within a few units of 255 at every bar of the test picture
(GStreamer's converter rounds where the shader does not). Software
decoding is the decoder's own cost, which NV12 cannot lower.

## Consequences

- A hardware decoder now saves what it should: the CPU no longer
  converts what the GPU made.
- Frames carry 1.5 bytes a pixel, not 4: less to copy between the
  processes and to upload.
- A film's turn (`videoflip`) and subtitles are applied in NV12, as
  they were in BGRA.
- The worker's checks and tests read frames in either form
  (`tools/media/check.py --planar`; the turned clip is checked both
  ways).
- Measured on one machine, as `AGENTS.md` asks of a choice by hardware:
  the mechanism does not depend on it (NV12 is what decoders make, and
  the conversion is a shader's on any GPU wgpu drives, a software
  renderer's too), so it holds where the gain is smaller.
