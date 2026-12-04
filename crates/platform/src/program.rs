//! Whether a file is a program by its bytes (ADR-159, amended): what a
//! double-click may run where the user chose so. A menu types a program by
//! its name, reading nothing (`mime::may_be_a_program`); opening it reads
//! its head, on the worker that opens it, and only what the system can
//! start is a program here:
//!
//! - a script: its first bytes are `#!`, which names its interpreter;
//! - an ELF executable: of type `ET_EXEC`, or `ET_DYN` with an interpreter
//!   (`PT_INTERP`, a position-independent program) or marked a
//!   position-independent executable (`DF_1_PIE`, a static one), never a
//!   library;
//! - a Mach-O executable (`MH_EXECUTE`), whole or in a universal file.
//!
//! What the name says plays no part here: a photo marked executable (every
//! file of a drive made for Windows is) is no program. The name is asked
//! apart, first (`mime::may_be_a_program`, as the menu's Run asks it): a
//! program named `notes.txt` opens as a text, never runs on a double-click.
//!
//! What a program names to start it ([`starter_of`]: a script's
//! interpreter, an ELF program's loader) is read only once a start failed,
//! to say why where the system says only that something was not found
//! (`process::spawn`).

use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// What a program is, by its bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Program {
    /// Its first line names its interpreter (`#!`).
    Script,
    /// A compiled program the system starts itself (ELF, Mach-O).
    Binary,
}

/// What the file at `path` is as a program, if it is one by its bytes. A
/// link is followed; what is no regular file is never opened. Reads at
/// most a few kilobytes: call from a worker, in the file's lane.
#[must_use]
pub fn of_path(path: &Path) -> Option<Program> {
    let mut file = crate::file::open_regular(path).ok()?;
    of_reader(&mut file).ok().flatten()
}

/// [`of_path`] of what `reader` holds, from its start.
///
/// # Errors
/// A read that fails other than at the end.
pub fn of_reader<R: Read + Seek>(reader: &mut R) -> io::Result<Option<Program>> {
    let mut head = [0u8; 64];
    let read = read_up_to(reader, &mut head)?;
    let head = &head[..read];
    if head.starts_with(b"#!") {
        return Ok(Some(Program::Script));
    }
    if head.starts_with(b"\x7fELF") {
        return Ok(elf_runs(reader, head)?.then_some(Program::Binary));
    }
    Ok(macho_runs(reader, head)?.then_some(Program::Binary))
}

/// What a program names for the system to start it with: the system
/// starts that, which runs the program, and a start refused as "not
/// found" may mean it is that which is not there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Starter {
    /// The interpreter a script's first line names (`#!/bin/sh`), as the
    /// system reads it: up to a space, a tab or the line's end, a carriage
    /// return left on the line (by an editor on Windows) included.
    Interpreter(PathBuf),
    /// The loader an ELF program names (`PT_INTERP`, the C library's
    /// dynamic linker): a program built for another system may name one
    /// this system has not (a usual one on NixOS, glibc's on a musl one).
    Loader(PathBuf),
}

/// What the program at `path` names to start it, if it is a script or an
/// ELF program that names one. A link is followed; what is no regular
/// file is never opened. Reads at most a few kilobytes: call from a
/// worker, in the file's lane.
#[must_use]
pub fn starter_of(path: &Path) -> Option<Starter> {
    let mut file = crate::file::open_regular(path).ok()?;
    starter_of_reader(&mut file).ok().flatten()
}

/// How much of a script's first line the system reads for its interpreter
/// (Linux's `BINPRM_BUF_SIZE`): a name cut there is no name it starts.
const FIRST_LINE: usize = 256;
/// The longest path a loader is named by (`PATH_MAX`).
const LONGEST_LOADER: u64 = 4096;

/// [`starter_of`] of what `reader` holds, from its start.
///
/// # Errors
/// A read that fails other than at the end.
pub fn starter_of_reader<R: Read + Seek>(reader: &mut R) -> io::Result<Option<Starter>> {
    let mut head = [0u8; FIRST_LINE];
    let read = read_up_to(reader, &mut head)?;
    let head = &head[..read];
    if let Some(line) = head.strip_prefix(b"#!") {
        return Ok(interpreter_of(line).map(Starter::Interpreter));
    }
    if !head.starts_with(b"\x7fELF") {
        return Ok(None);
    }
    let Some(elf) = Elf::of(head) else {
        return Ok(None);
    };
    if !matches!(elf.u16(head, 16), Some(ET_EXEC | ET_DYN)) {
        return Ok(None);
    }
    let Some((headers, entry)) = elf_headers(reader, elf, head)? else {
        return Ok(None);
    };
    for header in headers.chunks_exact(entry) {
        if elf.u32(header, 0) != Some(PT_INTERP) {
            continue;
        }
        // p_offset and p_filesz.
        let (offset, size) = if elf.wide {
            (elf.u64(header, 8), elf.u64(header, 32))
        } else {
            (
                elf.u32(header, 4).map(u64::from),
                elf.u32(header, 16).map(u64::from),
            )
        };
        let (Some(offset), Some(size)) = (offset, size) else {
            return Ok(None);
        };
        let Ok(size) = usize::try_from(size.min(LONGEST_LOADER)) else {
            return Ok(None);
        };
        let Some(named) = read_at(reader, offset, size)? else {
            return Ok(None);
        };
        // Ended by a NUL, which the size counts.
        let named = named.split(|&b| b == 0).next().unwrap_or_default();
        return Ok((!named.is_empty())
            .then(|| Starter::Loader(skwir_core::os_path::from_bytes(named.to_vec()).into())));
    }
    Ok(None)
}

/// The interpreter a script's first `line` names, after its `#!`, as
/// Linux's `binfmt_script` reads it: spaces and tabs before it passed by,
/// then up to a space, a tab, a NUL or the line's end. `None` where none is
/// named, or where the line runs past what the system reads, which it
/// refuses.
fn interpreter_of(line: &[u8]) -> Option<PathBuf> {
    let line = match line.iter().position(|&b| b == b'\n') {
        Some(end) => &line[..end],
        // No end within what the system reads: a name it may have cut.
        None if line.len() + 2 >= FIRST_LINE => return None,
        None => line,
    };
    let start = line.iter().position(|&b| b != b' ' && b != b'\t')?;
    let name = &line[start..];
    let end = name
        .iter()
        .position(|&b| matches!(b, b' ' | b'\t' | 0))
        .unwrap_or(name.len());
    let name = &name[..end];
    (!name.is_empty()).then(|| skwir_core::os_path::from_bytes(name.to_vec()).into())
}

/// Read into `buf` until it is full or the reader ends; how much was read.
fn read_up_to<R: Read>(reader: &mut R, buf: &mut [u8]) -> io::Result<usize> {
    let mut filled = 0;
    while filled < buf.len() {
        match reader.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(filled)
}

/// Read exactly `len` bytes at `offset`, or `None` where the file is
/// shorter.
fn read_at<R: Read + Seek>(reader: &mut R, offset: u64, len: usize) -> io::Result<Option<Vec<u8>>> {
    reader.seek(SeekFrom::Start(offset))?;
    let mut buf = vec![0; len];
    let read = read_up_to(reader, &mut buf)?;
    Ok((read == len).then_some(buf))
}

/// How an ELF file says its numbers.
#[derive(Clone, Copy)]
struct Elf {
    wide: bool,
    big: bool,
}

impl Elf {
    /// How the ELF file whose `head` this is says its numbers, `None` for
    /// a class or an order no ELF file has.
    fn of(head: &[u8]) -> Option<Elf> {
        let (wide, big) = match (head.get(4), head.get(5)) {
            (Some(1), Some(1)) => (false, false),
            (Some(1), Some(2)) => (false, true),
            (Some(2), Some(1)) => (true, false),
            (Some(2), Some(2)) => (true, true),
            _ => return None,
        };
        Some(Elf { wide, big })
    }

    fn u16(self, b: &[u8], at: usize) -> Option<u16> {
        let bytes: [u8; 2] = b.get(at..at + 2)?.try_into().ok()?;
        Some(if self.big {
            u16::from_be_bytes(bytes)
        } else {
            u16::from_le_bytes(bytes)
        })
    }

    fn u32(self, b: &[u8], at: usize) -> Option<u32> {
        let bytes: [u8; 4] = b.get(at..at + 4)?.try_into().ok()?;
        Some(if self.big {
            u32::from_be_bytes(bytes)
        } else {
            u32::from_le_bytes(bytes)
        })
    }

    fn u64(self, b: &[u8], at: usize) -> Option<u64> {
        let bytes: [u8; 8] = b.get(at..at + 8)?.try_into().ok()?;
        Some(if self.big {
            u64::from_be_bytes(bytes)
        } else {
            u64::from_le_bytes(bytes)
        })
    }

    /// A word: 8 bytes in a 64-bit file, 4 in a 32-bit one.
    fn word(self, b: &[u8], at: usize) -> Option<u64> {
        if self.wide {
            self.u64(b, at)
        } else {
            self.u32(b, at).map(u64::from)
        }
    }
}

const ET_EXEC: u16 = 2;
const ET_DYN: u16 = 3;
const PT_DYNAMIC: u32 = 2;
const PT_INTERP: u32 = 3;
const DT_NULL: u64 = 0;
const DT_FLAGS_1: u64 = 0x6fff_fffb;
const DF_1_PIE: u64 = 0x0800_0000;
/// More program headers than any program has: a file saying more is no
/// program here.
const MOST_HEADERS: usize = 256;
/// The most of a dynamic section read for its flags.
const MOST_DYNAMIC: u64 = 64 * 1024;

/// Whether an ELF file (its `head`, from its start) is a program: an
/// executable, or a shared object that is one (an interpreter named, or
/// marked a position-independent executable).
fn elf_runs<R: Read + Seek>(reader: &mut R, head: &[u8]) -> io::Result<bool> {
    let Some(elf) = Elf::of(head) else {
        return Ok(false);
    };
    match elf.u16(head, 16) {
        Some(ET_EXEC) => return Ok(true),
        Some(ET_DYN) => {}
        _ => return Ok(false),
    }
    let Some((headers, entry)) = elf_headers(reader, elf, head)? else {
        return Ok(false);
    };
    let mut dynamic = None;
    for header in headers.chunks_exact(entry) {
        match elf.u32(header, 0) {
            Some(PT_INTERP) => return Ok(true),
            Some(PT_DYNAMIC) => {
                // p_offset and p_filesz.
                let (offset, size) = if elf.wide {
                    (elf.u64(header, 8), elf.u64(header, 32))
                } else {
                    (
                        elf.u32(header, 4).map(u64::from),
                        elf.u32(header, 16).map(u64::from),
                    )
                };
                dynamic = offset.zip(size);
            }
            _ => {}
        }
    }
    // A static position-independent executable has no interpreter: its
    // dynamic section says what it is.
    let Some((offset, size)) = dynamic else {
        return Ok(false);
    };
    let Ok(size) = usize::try_from(size.min(MOST_DYNAMIC)) else {
        return Ok(false);
    };
    let Some(section) = read_at(reader, offset, size)? else {
        return Ok(false);
    };
    let pair = if elf.wide { 16 } else { 8 };
    for entry in section.chunks_exact(pair) {
        let (Some(tag), Some(value)) = (elf.word(entry, 0), elf.word(entry, pair / 2)) else {
            break;
        };
        match tag {
            DT_NULL => break,
            DT_FLAGS_1 => return Ok(value & DF_1_PIE != 0),
            _ => {}
        }
    }
    Ok(false)
}

/// An ELF file's program headers (its `head` read from its start), and
/// the size of each; `None` where it says none, or more than it holds or
/// any program has.
fn elf_headers<R: Read + Seek>(
    reader: &mut R,
    elf: Elf,
    head: &[u8],
) -> io::Result<Option<(Vec<u8>, usize)>> {
    // Where the program headers are, and how many.
    let (phoff, phentsize, phnum) = if elf.wide {
        (elf.u64(head, 32), elf.u16(head, 54), elf.u16(head, 56))
    } else {
        (
            elf.u32(head, 28).map(u64::from),
            elf.u16(head, 42),
            elf.u16(head, 44),
        )
    };
    let (Some(phoff), Some(phentsize), Some(phnum)) = (phoff, phentsize, phnum) else {
        return Ok(None);
    };
    let (entry, count) = (usize::from(phentsize), usize::from(phnum));
    let least = if elf.wide { 56 } else { 32 };
    if entry < least || count == 0 || count > MOST_HEADERS {
        return Ok(None);
    }
    Ok(read_at(reader, phoff, entry * count)?.map(|headers| (headers, entry)))
}

const MH_EXECUTE: u32 = 2;
/// Fewer architectures than this in a universal file: a Java class, which
/// begins with the same four bytes, gives its version there, 45 and up.
const MOST_ARCHITECTURES: u32 = 30;

/// Whether a Mach-O file (its `head`, from its start) is an executable, or
/// a universal file whose first architecture is one.
fn macho_runs<R: Read + Seek>(reader: &mut R, head: &[u8]) -> io::Result<bool> {
    let Some(magic) = head.get(..4) else {
        return Ok(false);
    };
    let filetype = |head: &[u8], big: bool| {
        let bytes: [u8; 4] = head.get(12..16)?.try_into().ok()?;
        Some(if big {
            u32::from_be_bytes(bytes)
        } else {
            u32::from_le_bytes(bytes)
        })
    };
    match magic {
        // 32 and 64 bits, little-endian (every Mac's) and big-endian.
        [0xce | 0xcf, 0xfa, 0xed, 0xfe] => Ok(filetype(head, false) == Some(MH_EXECUTE)),
        [0xfe, 0xed, 0xfa, 0xce | 0xcf] => Ok(filetype(head, true) == Some(MH_EXECUTE)),
        // A universal file: its first architecture's offset, then that
        // architecture's header (32-bit fat_arch: cputype, cpusubtype,
        // offset; the 64-bit kind's offset is 8 bytes).
        [0xca, 0xfe, 0xba, 0xbe | 0xbf] => {
            let wide = magic[3] == 0xbf;
            let Some(count) = head
                .get(4..8)
                .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
            else {
                return Ok(false);
            };
            if count == 0 || count >= MOST_ARCHITECTURES {
                return Ok(false);
            }
            let offset = if wide {
                head.get(16..24)
                    .map(|b| u64::from_be_bytes(b.try_into().unwrap_or_default()))
            } else {
                head.get(16..20)
                    .map(|b| u64::from(u32::from_be_bytes(b.try_into().unwrap_or_default())))
            };
            let Some(offset) = offset else {
                return Ok(false);
            };
            let Some(inner) = read_at(reader, offset, 16)? else {
                return Ok(false);
            };
            match inner.get(..4) {
                Some([0xce | 0xcf, 0xfa, 0xed, 0xfe]) => {
                    Ok(filetype(&inner, false) == Some(MH_EXECUTE))
                }
                Some([0xfe, 0xed, 0xfa, 0xce | 0xcf]) => {
                    Ok(filetype(&inner, true) == Some(MH_EXECUTE))
                }
                _ => Ok(false),
            }
        }
        _ => Ok(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    /// A 64-bit little-endian ELF file of `kind`, with `headers` program
    /// headers (type, offset, size) after its header, and `tail` at 0x200.
    fn elf64(kind: u16, headers: &[(u32, u64, u64)], tail: &[u8]) -> Vec<u8> {
        let mut b = vec![0u8; 0x200];
        b[..4].copy_from_slice(b"\x7fELF");
        b[4] = 2;
        b[5] = 1;
        b[6] = 1;
        b[16..18].copy_from_slice(&kind.to_le_bytes());
        b[32..40].copy_from_slice(&64u64.to_le_bytes());
        b[54..56].copy_from_slice(&56u16.to_le_bytes());
        b[56..58].copy_from_slice(&u16::try_from(headers.len()).unwrap().to_le_bytes());
        for (i, (kind, offset, size)) in headers.iter().enumerate() {
            let at = 64 + i * 56;
            b[at..at + 4].copy_from_slice(&kind.to_le_bytes());
            b[at + 8..at + 16].copy_from_slice(&offset.to_le_bytes());
            b[at + 32..at + 40].copy_from_slice(&size.to_le_bytes());
        }
        b.extend_from_slice(tail);
        b
    }

    fn of(bytes: &[u8]) -> Option<Program> {
        of_reader(&mut Cursor::new(bytes)).unwrap()
    }

    #[test]
    fn a_script_names_its_interpreter() {
        assert_eq!(of(b"#!/bin/sh\necho hi\n"), Some(Program::Script));
        assert_eq!(of(b"echo hi\n"), None, "a shell's lines without #!");
        assert_eq!(of(b""), None);
    }

    #[test]
    fn an_elf_program_runs_and_a_library_does_not() {
        assert_eq!(of(&elf64(ET_EXEC, &[], &[])), Some(Program::Binary));
        // A position-independent program names its interpreter.
        assert_eq!(
            of(&elf64(ET_DYN, &[(1, 0, 0), (PT_INTERP, 0x200, 28)], &[])),
            Some(Program::Binary)
        );
        // A library has neither an interpreter nor the PIE flag.
        let mut dynamic = Vec::new();
        for (tag, value) in [(1u64, 5u64), (DT_FLAGS_1, 0x1), (DT_NULL, 0)] {
            dynamic.extend_from_slice(&tag.to_le_bytes());
            dynamic.extend_from_slice(&value.to_le_bytes());
        }
        assert_eq!(
            of(&elf64(ET_DYN, &[(PT_DYNAMIC, 0x200, 48)], &dynamic)),
            None
        );
        // A static PIE says so in its dynamic section.
        let mut pie = Vec::new();
        for (tag, value) in [(DT_FLAGS_1, DF_1_PIE | 0x1), (DT_NULL, 0)] {
            pie.extend_from_slice(&tag.to_le_bytes());
            pie.extend_from_slice(&value.to_le_bytes());
        }
        assert_eq!(
            of(&elf64(ET_DYN, &[(PT_DYNAMIC, 0x200, 32)], &pie)),
            Some(Program::Binary)
        );
        // An object file, a core dump.
        assert_eq!(of(&elf64(1, &[], &[])), None);
        assert_eq!(of(&elf64(4, &[], &[])), None);
    }

    #[test]
    fn a_cut_or_lying_elf_is_no_program() {
        assert_eq!(of(b"\x7fELF"), None);
        let mut lying = elf64(ET_DYN, &[(PT_INTERP, 0, 0)], &[]);
        // Says more headers than the file holds.
        lying[56..58].copy_from_slice(&200u16.to_le_bytes());
        assert_eq!(of(&lying), None);
        lying[56..58].copy_from_slice(&1000u16.to_le_bytes());
        assert_eq!(of(&lying), None, "more than any program has");
        let mut far = elf64(ET_DYN, &[(PT_DYNAMIC, 1 << 40, 32)], &[]);
        assert_eq!(of(&far), None, "a dynamic section past its end");
        far[16] = 9;
        assert_eq!(of(&far), None);
    }

    #[test]
    fn a_big_endian_and_a_32_bit_elf_are_read() {
        // 32-bit big-endian ET_EXEC.
        let mut b = vec![0u8; 64];
        b[..4].copy_from_slice(b"\x7fELF");
        b[4] = 1;
        b[5] = 2;
        b[16..18].copy_from_slice(&ET_EXEC.to_be_bytes());
        assert_eq!(of(&b), Some(Program::Binary));
        // 32-bit little-endian ET_DYN with an interpreter.
        let mut d = vec![0u8; 0x100];
        d[..4].copy_from_slice(b"\x7fELF");
        d[4] = 1;
        d[5] = 1;
        d[16..18].copy_from_slice(&ET_DYN.to_le_bytes());
        d[28..32].copy_from_slice(&52u32.to_le_bytes());
        d[42..44].copy_from_slice(&32u16.to_le_bytes());
        d[44..46].copy_from_slice(&1u16.to_le_bytes());
        d[52..56].copy_from_slice(&PT_INTERP.to_le_bytes());
        assert_eq!(of(&d), Some(Program::Binary));
    }

    #[test]
    fn a_mac_program_runs_whole_or_universal() {
        let mut thin = vec![0xcf, 0xfa, 0xed, 0xfe, 0x0c, 0, 0, 0x01, 0, 0, 0, 0];
        thin.extend_from_slice(&MH_EXECUTE.to_le_bytes());
        thin.resize(64, 0);
        assert_eq!(of(&thin), Some(Program::Binary));
        let mut library = thin.clone();
        library[12..16].copy_from_slice(&6u32.to_le_bytes());
        assert_eq!(of(&library), None, "a dylib");
        // A universal file with one architecture at 0x40.
        let mut fat = vec![0xca, 0xfe, 0xba, 0xbe];
        fat.extend_from_slice(&1u32.to_be_bytes());
        fat.extend_from_slice(&[0; 8]);
        fat.extend_from_slice(&0x40u32.to_be_bytes());
        fat.resize(0x40, 0);
        fat.extend_from_slice(&thin);
        assert_eq!(of(&fat), Some(Program::Binary));
        // A Java class: the same magic, then its version.
        let mut class = vec![0xca, 0xfe, 0xba, 0xbe, 0, 0, 0, 61];
        class.resize(64, 0);
        assert_eq!(of(&class), None);
    }

    #[test]
    fn a_picture_marked_executable_is_no_program() {
        assert_eq!(of(b"\xff\xd8\xff\xe0\0\x10JFIF\0"), None);
        assert_eq!(of(b"\x89PNG\r\n\x1a\n"), None);
    }

    fn starter(bytes: &[u8]) -> Option<Starter> {
        starter_of_reader(&mut Cursor::new(bytes)).unwrap()
    }

    fn interpreter(name: &str) -> Starter {
        Starter::Interpreter(PathBuf::from(name))
    }

    /// The interpreter is read as Linux reads it: spaces before it passed
    /// by, ended by a space, a tab or the line's end, a carriage return
    /// kept.
    #[test]
    fn a_script_s_interpreter_is_read_as_the_system_reads_it() {
        assert_eq!(
            starter(b"#!/bin/sh\necho hi\n"),
            Some(interpreter("/bin/sh"))
        );
        assert_eq!(
            starter(b"#! \t/usr/bin/env python3\n"),
            Some(interpreter("/usr/bin/env"))
        );
        assert_eq!(
            starter(b"#!/bin/bash\t-e\n"),
            Some(interpreter("/bin/bash"))
        );
        assert_eq!(
            starter(b"#!/bin/sh"),
            Some(interpreter("/bin/sh")),
            "a line with no end"
        );
        assert_eq!(
            starter(b"#!/bin/sh\r\necho hi\r\n"),
            Some(interpreter("/bin/sh\r"))
        );
        assert_eq!(starter(b"#!  \n/bin/sh\n"), None, "nothing named");
        assert_eq!(starter(b"#!"), None);
        let mut long = b"#!/".to_vec();
        long.resize(FIRST_LINE + 10, b'a');
        assert_eq!(starter(&long), None, "a name past what the system reads");
        assert_eq!(starter(b"echo hi\n"), None);
    }

    #[test]
    fn an_elf_program_s_loader_is_read() {
        let loader = b"/lib64/ld-linux-x86-64.so.2\0";
        let size = u64::try_from(loader.len()).unwrap();
        for kind in [ET_EXEC, ET_DYN] {
            assert_eq!(
                starter(&elf64(kind, &[(1, 0, 0), (PT_INTERP, 0x200, size)], loader)),
                Some(Starter::Loader(PathBuf::from(
                    "/lib64/ld-linux-x86-64.so.2"
                )))
            );
        }
        // A static program names none, nor does a library or an object.
        assert_eq!(starter(&elf64(ET_EXEC, &[], &[])), None);
        assert_eq!(
            starter(&elf64(ET_DYN, &[(PT_DYNAMIC, 0x200, 0)], &[])),
            None
        );
        assert_eq!(
            starter(&elf64(1, &[(PT_INTERP, 0x200, size)], loader)),
            None
        );
        // One past the file's end, or empty.
        assert_eq!(
            starter(&elf64(ET_EXEC, &[(PT_INTERP, 1 << 40, size)], &[])),
            None
        );
        assert_eq!(
            starter(&elf64(ET_EXEC, &[(PT_INTERP, 0x200, 1)], b"\0")),
            None
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_file_on_disk_is_read_and_a_folder_is_not() {
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("go");
        std::fs::write(&script, "#!/bin/sh\n").unwrap();
        assert_eq!(of_path(&script), Some(Program::Script));
        assert_eq!(starter_of(&script), Some(interpreter("/bin/sh")));
        assert_eq!(of_path(dir.path()), None);
        assert_eq!(starter_of(dir.path()), None);
        assert_eq!(of_path(&dir.path().join("missing")), None);
    }
}
