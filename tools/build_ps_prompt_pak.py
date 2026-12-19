#!/usr/bin/env python3
"""Build DS4NativePlayStation_p.pak for the GTA Trilogy Definitive Edition
(GTA III, Vice City, San Andreas - the shared controller UI files in pakchunk1
are identical in all three games, so one pak works for all of them).

What the pak changes (all assets come from the game's own pakchunk1):
  * T_Generic_controller_BC, T_XboxOne_controller_BC, T_XboxX_controller_BC:
    base mip + mips 512..32 are replaced with the game's DualShock 4 diagram
    (from T_PS4_controller_BC), keeping the original 11-mip container layout.
  * ControllerUI_Base.uexp (the generic PC layout used on Windows): the slot
    anchors of its 16 callout labels are moved to the DualShock 4 positions
    from ControllerUI_PS4.uexp, so labels line up with the baked callout lines
    of the DualShock 4 diagram. Blueprint bytecode and file size are unchanged.
  * ControllerUI_XBoxOne.uexp / ControllerUI_XBoxSX.uexp: replaced with the
    DualShock 4 slot layout from ControllerUI_PS4.uexp.

Requirements: Python 3.10+, Pillow, numpy, and repak CLI (trumank/repak).
Usage:
  python tools/build_ps_prompt_pak.py \
      --paks "C:/Games/.../Gameface/Content/Paks" \
      --repak path/to/repak.exe \
      --out dist/DS4NativePlayStation_p.pak
"""

from __future__ import annotations

import argparse
import shutil
import struct
import subprocess
import tempfile
from pathlib import Path

import numpy as np
from PIL import Image

# UE4 cooked .uexp files from repak unpack end with the 4-byte package tag.
# When a file is supplied by a mod pak, the export serial size does not include
# that trailing tag, so override files must be trimmed by 4 bytes.
PACKAGE_TAG = bytes.fromhex("c1832a9e")

# T_PS5_controller_BC.uexp layout (1024x1024 base + 10 mips).
BASE_PIXEL_OFFSET = 240
MIP_PIXEL_OFFSETS = (0x100114, 0x140140, 0x150164, 0x154188, 0x1551AC)
MIP_SIZES = (512, 256, 128, 64, 32)


def decode_bc3(data: bytes, width: int, height: int) -> Image.Image:
    out = bytearray(width * height * 4)
    off = 0
    for by in range(height // 4):
        for bx in range(width // 4):
            blk = data[off : off + 16]
            off += 16
            a0, a1 = blk[0], blk[1]
            abits = int.from_bytes(blk[2:8], "little")
            if a0 > a1:
                alphas = [a0, a1] + [((7 - i) * a0 + i * a1) // 7 for i in range(1, 7)]
            else:
                alphas = [a0, a1] + [((5 - i) * a0 + i * a1) // 5 for i in range(1, 5)] + [0, 255]
            c0, c1 = struct.unpack_from("<HH", blk, 8)

            def rgb565(c: int) -> tuple[int, int, int]:
                r, g, b = (c >> 11) & 31, (c >> 5) & 63, c & 31
                return ((r << 3) | (r >> 2), (g << 2) | (g >> 4), (b << 3) | (b >> 2))

            r0, g0, b0 = rgb565(c0)
            r1, g1, b1 = rgb565(c1)
            if c0 > c1:
                cols = [
                    (r0, g0, b0),
                    (r1, g1, b1),
                    ((2 * r0 + r1) // 3, (2 * g0 + g1) // 3, (2 * b0 + b1) // 3),
                    ((r0 + 2 * r1) // 3, (g0 + 2 * g1) // 3, (b0 + 2 * b1) // 3),
                ]
            else:
                cols = [
                    (r0, g0, b0),
                    (r1, g1, b1),
                    ((r0 + r1) // 2, (g0 + g1) // 2, (b0 + b1) // 2),
                    (0, 0, 0),
                ]
            cbits = int.from_bytes(blk[12:16], "little")
            for py in range(4):
                for px in range(4):
                    idx = py * 4 + px
                    alpha = alphas[(abits >> (3 * idx)) & 7]
                    r, g, b = cols[(cbits >> (2 * idx)) & 3]
                    o = ((by * 4 + py) * width + (bx * 4 + px)) * 4
                    out[o : o + 4] = bytes((r, g, b, alpha))
    return Image.frombytes("RGBA", (width, height), bytes(out))


def encode_bc3(image: Image.Image) -> bytes:
    if image.width < 4 or image.height < 4:
        image = image.resize((4, 4), Image.Resampling.NEAREST)
    arr = np.array(image.convert("RGBA")).astype(np.int32)
    h, w, _ = arr.shape
    out = bytearray()
    for by in range(h // 4):
        for bx in range(w // 4):
            blk = arr[by * 4 : by * 4 + 4, bx * 4 : bx * 4 + 4].reshape(-1, 4)
            al = blk[:, 3]
            a0, a1 = int(al.max()), int(al.min())
            if a0 == a1:
                abytes = bytes([a0, a1]) + bytes(6)
            else:
                pal = [a0, a1] + [((7 - i) * a0 + i * a1) // 7 for i in range(1, 7)]
                abits = 0
                for i, v in enumerate(al):
                    ix = min(range(8), key=lambda j: abs(pal[j] - int(v)))
                    abits |= (ix & 7) << (3 * i)
                abytes = bytes([a0, a1]) + abits.to_bytes(6, "little")
            rgb = blk[:, :3]
            c0, c1 = rgb.min(axis=0), rgb.max(axis=0)
            i0 = ((int(c0[0]) >> 3) << 11) | ((int(c0[1]) >> 2) << 5) | (int(c0[2]) >> 3)
            i1 = ((int(c1[0]) >> 3) << 11) | ((int(c1[1]) >> 2) << 5) | (int(c1[2]) >> 3)
            if i0 < i1:
                i0, i1 = i1, i0
            if i0 == i1:
                cbytes = struct.pack("<HH", i0, i1) + bytes(4)
            else:
                r0, g0, b0 = (i0 >> 11) & 31, (i0 >> 5) & 63, i0 & 31
                r1, g1, b1 = (i1 >> 11) & 31, (i1 >> 5) & 63, i1 & 31
                p0 = [(r0 << 3) | (r0 >> 2), (g0 << 2) | (g0 >> 4), (b0 << 3) | (b0 >> 2)]
                p1 = [(r1 << 3) | (r1 >> 2), (g1 << 2) | (g1 >> 4), (b1 << 3) | (b1 >> 2)]
                pal = [p0, p1, [(2 * a + b) // 3 for a, b in zip(p0, p1)], [(a + 2 * b) // 3 for a, b in zip(p0, p1)]]
                cbits = 0
                for i in range(16):
                    pix = rgb[i]
                    d = [int((pix[0] - p[0]) ** 2 + (pix[1] - p[1]) ** 2 + (pix[2] - p[2]) ** 2) for p in pal]
                    ix = min(range(4), key=lambda j: d[j])
                    cbits |= ix << (2 * i)
                cbytes = struct.pack("<HHI", i0, i1, cbits)
            out += abytes + cbytes
    return bytes(out)


def strip_tag(data: bytes) -> bytes:
    if not data.endswith(PACKAGE_TAG):
        raise ValueError("unexpected .uexp tail (expected UE package tag)")
    return data[:-4]


# ControllerButtonIDDefinitions enumerator order (index -> internal button id).
BUTTON_NAMES = {
    0: "A",
    1: "B",
    2: "X",
    3: "Y",
    4: "START",
    5: "BACK",
    6: "L1",
    7: "R1",
    8: "DPADUP",
    9: "DPADDOWN",
    10: "DPADLEFT",
    11: "DPADRIGHT",
    12: "L3",
    13: "R3",
    14: "L2_DIGITAL",
    15: "R2_DIGITAL",
    16: "AXIS_X1",
    17: "AXIS_Y1",
    18: "AXIS_X2",
    19: "AXIS_Y2",
    20: "AXIS_L2",
    21: "AXIS_R2",
}


def parse_name_table(uasset: bytes) -> list[str]:
    """Read the FName table of a cooked UE4 .uasset (GTA DE package layout)."""
    name_count = struct.unpack_from("<i", uasset, 0x29)[0]
    name_offset = struct.unpack_from("<i", uasset, 0x2D)[0]
    if not (0 < name_count < 2000 and 0 < name_offset < len(uasset)):
        raise ValueError("unexpected .uasset header")
    names: list[str] = []
    p = name_offset
    for _ in range(name_count):
        length = struct.unpack_from("<i", uasset, p)[0]
        p += 4
        if length <= 0 or p + length + 4 > len(uasset):
            raise ValueError("unexpected .uasset name table")
        names.append(uasset[p : p + length - 1].decode("latin1"))
        p += length + 4
    return names


def enum_name_indexes(names: list[str]) -> dict[int, str]:
    """Map FName index of ControllerButtonIDDefinitions::NewEnumeratorN -> id."""
    prefix = "ControllerButtonIDDefinitions::NewEnumerator"
    out: dict[int, str] = {}
    for i, s in enumerate(names):
        if s.startswith(prefix):
            n = int(s[len(prefix) :])
            if n in BUTTON_NAMES:
                out[i] = BUTTON_NAMES[n]
    return out


def read_controller_layout(
    uexp: bytes, uasset: bytes, anchor_offset: int, count: int
) -> list[tuple[str, float, float, float, float]]:
    """Decode (button, x1, y1, x2, y2) for each ButtonLayouts entry.

    Each ControllerButtonLayout struct is 0x1db bytes of tagged properties;
    the ButtonValue FName sits 0x6a bytes before its Anchors.Minimum.X float
    (the first of the layout floats: x1, y1, then x2, y2 at +0x39).
    """
    names = parse_name_table(uasset)
    idx_to_button = enum_name_indexes(names)
    entries = []
    stride = 0x1DB
    for k in range(count):
        b0 = anchor_offset + k * stride
        bv = struct.unpack_from("<I", uexp, b0 - 0x6A)[0]
        if bv not in idx_to_button:
            raise ValueError(f"unknown ButtonValue name index {bv} in entry {k}")
        x1, y1 = struct.unpack_from("<ff", uexp, b0)
        x2, y2 = struct.unpack_from("<ff", uexp, b0 + 0x39)
        entries.append((idx_to_button[bv], x1, y1, x2, y2))
    return entries


def patch_base_layout(
    base_uexp: bytes, base_uasset: bytes, ps4_uexp: bytes, ps4_uasset: bytes
) -> bytes:
    """Move ControllerUI_Base callout slots to the DualShock 4 positions.

    ControllerUI_Base is the widget instantiated on PC and it owns the 16
    generic callout labels. Its ButtonLayouts array keeps 16 entries, so only
    the anchor floats of each entry are rewritten in place; the array count,
    bytecode and file length stay untouched. The two PC-absent slots (Share /
    Options) simply remain without labels, as they have no action.
    """
    if len(base_uexp) != 41689 or base_uexp[-4:] != PACKAGE_TAG:
        raise ValueError("unexpected ControllerUI_Base.uexp size or tail")
    if len(ps4_uexp) != 9908 or ps4_uexp[-4:] != PACKAGE_TAG:
        raise ValueError("unexpected ControllerUI_PS4.uexp size or tail")

    base_layout = read_controller_layout(base_uexp, base_uasset, 0x6783, 16)
    ps4_layout = {
        button: (x1, y1, x2, y2)
        for button, x1, y1, x2, y2 in read_controller_layout(ps4_uexp, ps4_uasset, 0x54F, 18)
    }
    out = bytearray(base_uexp)
    stride = 0x1DB
    for k, (button, _x1, _y1, _x2, _y2) in enumerate(base_layout):
        if button not in ps4_layout:
            raise ValueError(f"button {button} missing in ControllerUI_PS4 layout")
        px1, py1, px2, py2 = ps4_layout[button]
        b0 = 0x6783 + k * stride
        struct.pack_into("<ff", out, b0, px1, py1)
        struct.pack_into("<ff", out, b0 + 0x39, px2, py2)
    return strip_tag(bytes(out))


def build_ds4_texture(ps4_uexp: bytes, ps5_uexp: bytes) -> bytes:
    """Return T_Generic/T_Xbox* compatible 11-mip texture with DualShock 4 pixels."""
    if len(ps4_uexp) != 1048844 or len(ps5_uexp) != 1398756:
        raise ValueError("unexpected controller texture sizes")
    if ps4_uexp[-4:] != PACKAGE_TAG or ps5_uexp[-4:] != PACKAGE_TAG:
        raise ValueError("unexpected controller texture tail")

    base = decode_bc3(ps4_uexp[BASE_PIXEL_OFFSET : BASE_PIXEL_OFFSET + 1024 * 1024], 1024, 1024)
    out = bytearray(ps5_uexp)
    out[BASE_PIXEL_OFFSET : BASE_PIXEL_OFFSET + 1024 * 1024] = ps4_uexp[
        BASE_PIXEL_OFFSET : BASE_PIXEL_OFFSET + 1024 * 1024
    ]
    for size, off in zip(MIP_SIZES, MIP_PIXEL_OFFSETS):
        encoded = encode_bc3(base.resize((size, size), Image.Resampling.LANCZOS))
        out[off : off + size * size] = encoded
    return strip_tag(bytes(out))


def unpack(paks_dir: Path, repak: Path, temp_dir: Path, files: list[str]) -> None:
    pak = paks_dir / "pakchunk1-WindowsNoEditor.pak"
    if not pak.exists():
        raise SystemExit(f"pakchunk1 not found: {pak}")
    cmd = [str(repak), "unpack", str(pak), "-o", str(temp_dir)]
    for f in files:
        cmd += ["-i", f]
    subprocess.run(cmd, check=True)


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--paks", required=True, type=Path, help="Gameface/Content/Paks directory")
    ap.add_argument("--repak", required=True, type=Path, help="path to repak.exe")
    ap.add_argument("--out", required=True, type=Path, help="output .pak path")
    args = ap.parse_args()

    materials = "Gameface/Content/Common/UI/Materials"
    objects = "Gameface/Content/Common/UI/Tabs/Options/AdjustableControlsControllerObjects"
    files = [
        f"{materials}/T_Generic_controller_BC.uasset",
        f"{materials}/T_Generic_controller_BC.uexp",
        f"{materials}/T_XboxOne_controller_BC.uasset",
        f"{materials}/T_XboxOne_controller_BC.uexp",
        f"{materials}/T_XboxX_controller_BC.uasset",
        f"{materials}/T_XboxX_controller_BC.uexp",
        f"{materials}/T_PS4_controller_BC.uexp",
        f"{materials}/T_PS5_controller_BC.uexp",
        f"{objects}/ControllerUI_PS4.uasset",
        f"{objects}/ControllerUI_PS4.uexp",
        f"{objects}/ControllerUI_XBoxOne.uexp",
        f"{objects}/ControllerUI_XBoxSX.uexp",
        f"{objects}/ControllerUI_Base.uasset",
        f"{objects}/ControllerUI_Base.uexp",
    ]
    with tempfile.TemporaryDirectory(prefix="ds4pak_") as tmp:
        tmp_path = Path(tmp)
        unpack(args.paks, args.repak, tmp_path / "base", files)
        base = tmp_path / "base" / "Gameface" / "Content"
        bm = base / "Common" / "UI" / "Materials"
        bo = base / "Common" / "UI" / "Tabs" / "Options" / "AdjustableControlsControllerObjects"

        ds4_tex = build_ds4_texture(
            (bm / "T_PS4_controller_BC.uexp").read_bytes(),
            (bm / "T_PS5_controller_BC.uexp").read_bytes(),
        )
        ps4_ui = strip_tag((bo / "ControllerUI_PS4.uexp").read_bytes())
        base_ui = patch_base_layout(
            (bo / "ControllerUI_Base.uexp").read_bytes(),
            (bo / "ControllerUI_Base.uasset").read_bytes(),
            (bo / "ControllerUI_PS4.uexp").read_bytes(),
            (bo / "ControllerUI_PS4.uasset").read_bytes(),
        )

        stage = tmp_path / "stage"
        sm = stage / "Common" / "UI" / "Materials"
        so = stage / "Common" / "UI" / "Tabs" / "Options" / "AdjustableControlsControllerObjects"
        sm.mkdir(parents=True)
        so.mkdir(parents=True)
        for name in ("T_Generic_controller_BC", "T_XboxOne_controller_BC", "T_XboxX_controller_BC"):
            shutil.copyfile(bm / f"{name}.uasset", sm / f"{name}.uasset")
            (sm / f"{name}.uexp").write_bytes(ds4_tex)
        for name in ("ControllerUI_XBoxOne.uexp", "ControllerUI_XBoxSX.uexp"):
            (so / name).write_bytes(ps4_ui)
        (so / "ControllerUI_Base.uexp").write_bytes(base_ui)

        args.out.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run(
            [
                str(args.repak),
                "pack",
                "--version",
                "V3",
                "--compression",
                "Zlib",
                "-m",
                "../../../Gameface/Content/",
                str(stage),
                str(args.out),
            ],
            check=True,
        )
        print(f"Built {args.out}")


if __name__ == "__main__":
    main()
