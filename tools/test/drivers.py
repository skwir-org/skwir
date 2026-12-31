"""The graphics drivers a window under test is given."""

import pathlib


def one_mesa(icd):
    """The variables that give a program lavapipe at `icd` (a Vulkan ICD
    file) and that same Mesa's EGL.

    wgpu loads EGL too, as it looks for GL's adapters, and EGL is the
    system's unless named. With another Mesa there than the ICD's, two
    versions of LLVM are in one process, and one calls into the other: the
    window aborts as it opens ("Rust cannot catch foreign exceptions"), as
    it did once a machine's Mesa moved before the flake's."""
    env = {"VK_ICD_FILENAMES": str(icd)}
    egl = pathlib.Path(icd).parents[2] / "glvnd/egl_vendor.d/50_mesa.json"
    if egl.is_file():
        env["__EGL_VENDOR_LIBRARY_FILENAMES"] = str(egl)
    return env
