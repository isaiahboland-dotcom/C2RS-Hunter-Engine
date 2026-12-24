"""patch_cemu_ops.py on a small hand-made ELF."""
import os
import struct
import sys

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
import patch_cemu_ops as ops  # noqa: E402

TEXT = 0x02000000


def make_elf(code, room):
    """An ELF with one code section (`code`, then `room` stub bytes) and the stubs' symbol."""
    text = b"".join(struct.pack(">I", w) for w in code) + bytes(room)
    strings = b"\0" + ops.STUBS.encode() + b"\0"
    symbols = bytes(16) + struct.pack(">IIIBBH", 1, TEXT + 4 * len(code), room, 0, 0, 1)
    body = text + strings + symbols
    headers = [
        (0,) * 10,
        (0, ops.SHT_PROGBITS, ops.SHF_EXECINSTR, TEXT, 52, len(text), 0, 0, 4, 0),
        (0, 3, 0, 0, 52 + len(text), len(strings), 0, 0, 1, 0),
        (0, ops.SHT_SYMTAB, 0, 0, 52 + len(text) + len(strings), len(symbols), 2, 0, 4, 16),
    ]
    head = bytearray(52)
    head[:6] = b"\x7fELF\x01\x02"
    struct.pack_into(">I", head, 32, 52 + len(body))
    struct.pack_into(">HH", head, 46, 40, len(headers))
    return head + body + b"".join(struct.pack(">10I", *h) for h in headers)


def words(elf, at, count):
    return list(struct.unpack_from(f">{count}I", elf, 52 + at))


def main():
    nop, crnand = 0x60000000, ops.xl(ops.CRNAND, 20, 8, 21)
    elf = make_elf([nop, crnand, nop], 24)
    assert ops.patch(elf) == 1
    # The site branches to the stub at +12, which branches back to +8.
    assert words(elf, 0, 3) == [nop, 0x48000008, nop]
    assert words(elf, 12, 3) == [ops.xl(257, 20, 8, 21), ops.xl(33, 20, 20, 20), 0x4BFFFFF4]
    # A second run changes nothing.
    again = bytes(elf)
    assert ops.patch(elf) == 0 and bytes(elf) == again
    # Too little room is an error, not a silent skip.
    try:
        ops.patch(make_elf([crnand, crnand], 12))
    except SystemExit:
        pass
    else:
        raise AssertionError("no error when the stubs are full")
    print("patch_cemu_ops: ok")


if __name__ == "__main__":
    main()
