#!/usr/bin/env python3
"""Rewrites the PowerPC instructions Cemu 2.6 cannot run in a linked ELF.

Cemu 2.6 implements `crnand` in neither its interpreter nor its recompiler: the
emulated program stays on the instruction for good (CEMU-01). The console runs
it. LLVM has no option against it alone (disabling `crbits` draws wrongly under
the recompiler), so each one becomes a branch to a stub in `c2_cemu_stubs`
(cemu_stubs.S): `crand`, `crnot`, branch back, with the same result.

Usage: patch_cemu_ops.py ELF
"""
import struct
import sys

STUBS = "c2_cemu_stubs"
SHT_PROGBITS, SHT_SYMTAB, SHF_EXECINSTR = 1, 2, 4
CRNOR, CRNAND, CRAND = 33, 225, 257


def xl(sub, bt, ba, bb):
    """A condition-register instruction (primary opcode 19)."""
    return 19 << 26 | bt << 21 | ba << 16 | bb << 11 | sub << 1


def is_crnand(word):
    return word >> 26 == 19 and word >> 1 & 0x3FF == CRNAND


def branch(source, target):
    offset = target - source
    if not -0x2000000 <= offset < 0x2000000:
        raise SystemExit(f"patch_cemu_ops: {source:#x} is too far from its stub")
    return 18 << 26 | offset & 0x3FFFFFC


def sections(elf):
    """(type, flags, address, offset, size, link) of each section."""
    if elf[:6] != b"\x7fELF\x01\x02":
        raise SystemExit("patch_cemu_ops: not a 32-bit big-endian ELF")
    table = struct.unpack_from(">I", elf, 32)[0]
    entry, count = struct.unpack_from(">HH", elf, 46)
    headers = (struct.unpack_from(">10I", elf, table + i * entry) for i in range(count))
    return [(h[1], h[2], h[3], h[4], h[5], h[6]) for h in headers]


def symbol(elf, all_sections, wanted):
    """(address, size) of a symbol."""
    for kind, _, _, offset, size, link in all_sections:
        if kind != SHT_SYMTAB:
            continue
        names = all_sections[link][3]
        for at in range(offset, offset + size, 16):
            name, value, length = struct.unpack_from(">III", elf, at)
            start = names + name
            if elf[start : elf.index(0, start)] == wanted.encode():
                return value, length
    raise SystemExit(f"patch_cemu_ops: no symbol {wanted}")


def patch(elf):
    """Patches `elf` (a bytearray) in place; returns how many it rewrote."""
    all_sections = sections(elf)
    stubs, room = symbol(elf, all_sections, STUBS)
    code = [
        (address, offset, size)
        for kind, flags, address, offset, size, _ in all_sections
        if kind == SHT_PROGBITS and flags & SHF_EXECINSTR
    ]
    stubs_at = next(o + stubs - a for a, o, s in code if a <= stubs < a + s)
    # Stubs of an earlier run are kept: new ones go after them.
    used = 0
    while used < room and struct.unpack_from(">I", elf, stubs_at + used)[0]:
        used += 12
    done = 0
    for address, offset, size in code:
        for i in range(0, size - 3, 4):
            site, at = address + i, offset + i
            word = struct.unpack_from(">I", elf, at)[0]
            if not is_crnand(word):
                continue
            if used + 12 > room:
                raise SystemExit("patch_cemu_ops: enlarge c2_cemu_stubs")
            bt, ba, bb = word >> 21 & 31, word >> 16 & 31, word >> 11 & 31
            stub = stubs + used
            struct.pack_into(
                ">III", elf, stubs_at + used,
                xl(CRAND, bt, ba, bb), xl(CRNOR, bt, bt, bt), branch(stub + 8, site + 4),
            )
            struct.pack_into(">I", elf, at, branch(site, stub))
            used += 12
            done += 1
    return done


def main(path):
    with open(path, "rb") as file:
        elf = bytearray(file.read())
    done = patch(elf)
    with open(path, "wb") as file:
        file.write(elf)
    print(f"patch_cemu_ops: rewrote {done} crnand")


if __name__ == "__main__":
    main(sys.argv[1])
