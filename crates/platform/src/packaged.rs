//! What installs skwir's helpers where this copy came from (ADR-041,
//! amended 2026-11-28), so that a missing one is named by what brings it:
//! the Linux packages hold each in a package of the table
//! `tools/package/packages` lists (`skwir-documents`), Nix's package builds
//! each under a flag of its own (`withMermaid`). The build is told which
//! (`SKWIR_PACKAGES`: `linux` from `tools/package/deb.sh`, `rpm.sh` and the
//! AUR's release PKGBUILD, whose packages `skwir-bin` installs as they
//! are; `linux-git` from `skwir-git`'s, whose packages take its suffix;
//! `nix` from `tools/package/nix/package.nix`), and the table is compiled
//! in, so nothing is read to say it. A build from the
//! source, or a bundle that carries every helper (the `AppImage`, the
//! tarball, Windows' and the Mac's), names none: the helper is named
//! itself.

use skwir_core::plugin::Installer;

/// The table of the Linux packages, as the source holds it.
const TABLE: &str = include_str!("../../../tools/package/packages");

/// How this copy's helpers are installed, as its build was told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Packaging {
    /// The Linux packages, by group, in tiers (`skwir-minimal`, `skwir`,
    /// `skwir-full`); `git` where the AUR's `skwir-git` built them, each
    /// named with its suffix (`skwir-documents-git`).
    Linux { git: bool },
    /// Nix's package, a flag for each helper.
    Nix,
}

/// This copy's packaging, `None` where its build was told none.
pub fn packaging() -> Option<Packaging> {
    told(option_env!("SKWIR_PACKAGES"))
}

fn told(said: Option<&str>) -> Option<Packaging> {
    match said? {
        "linux" => Some(Packaging::Linux { git: false }),
        "linux-git" => Some(Packaging::Linux { git: true }),
        "nix" => Some(Packaging::Nix),
        _ => None,
    }
}

impl Packaging {
    /// One of the Linux packages, as `tools/package/packages` names it
    /// (`skwir-full`), by the name this copy's packages have.
    #[must_use]
    pub fn package(self, package: &str) -> String {
        match self {
            Packaging::Linux { git: true } => format!("{package}-git"),
            Packaging::Linux { git: false } | Packaging::Nix => package.to_owned(),
        }
    }
}

/// What installs `program`, one of skwir's helpers, here: its package or
/// its flag; `None` where this copy's packaging names none, or the table
/// does not list it.
pub fn installer(program: &str) -> Option<Installer> {
    installer_in(packaging()?, program)
}

/// What a message names for a missing helper `program`: what installs
/// it here, else the program itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Install {
    /// Its own name: nothing here holds it that could be named (a build
    /// from the source).
    Program(String),
    /// The package holding it (`skwir-documents`): installing it brings
    /// what the helper links too.
    Package(String),
    /// The flag of Nix's package that builds it (`withMermaid`).
    NixFlag(String),
}

/// [`Install`] for `program`.
pub fn install(program: &str) -> Install {
    match installer(program) {
        Some(Installer::Package(package)) => Install::Package(package),
        Some(Installer::NixFlag(flag)) => Install::NixFlag(flag),
        None => Install::Program(program.to_owned()),
    }
}

fn installer_in(packaging: Packaging, program: &str) -> Option<Installer> {
    let (package, flag) = TABLE.lines().find_map(|line| {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words.as_slice() {
            // A program's line; `needs` and `tier` lines say what packages
            // need, and a comment nothing.
            [name, package, flag]
                if *name == program
                    && !name.starts_with('#')
                    && !matches!(*name, "needs" | "tier") =>
            {
                Some((*package, *flag))
            }
            _ => None,
        }
    })?;
    match packaging {
        Packaging::Linux { .. } => Some(Installer::Package(packaging.package(package))),
        Packaging::Nix => (flag != "-").then(|| Installer::NixFlag(flag.to_owned())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_helper_is_named_by_what_installs_it_where_its_build_says() {
        let linux = Packaging::Linux { git: false };
        assert_eq!(
            installer_in(linux, "skwir-mermaid-worker"),
            Some(Installer::Package("skwir-documents".to_owned()))
        );
        // skwir-git's packages, by their names.
        assert_eq!(
            installer_in(Packaging::Linux { git: true }, "skwir-mermaid-worker"),
            Some(Installer::Package("skwir-documents-git".to_owned()))
        );
        assert_eq!(
            installer_in(Packaging::Nix, "skwir-mermaid-worker"),
            Some(Installer::NixFlag("withMermaid".to_owned()))
        );
        assert_eq!(
            installer_in(linux, "skwir-module-worker"),
            Some(Installer::Package("skwir-wasm".to_owned()))
        );
        // skwir itself has no flag; a name the table lacks, nothing.
        assert_eq!(installer_in(Packaging::Nix, "skwir"), None);
        assert_eq!(installer_in(linux, "ffmpeg"), None);
        assert_eq!(installer_in(linux, "needs"), None);
        assert_eq!(told(None), None);
        assert_eq!(told(Some("linux")), Some(linux));
        assert_eq!(
            told(Some("linux-git")),
            Some(Packaging::Linux { git: true })
        );
        assert_eq!(told(Some("flatpak")), None);
    }

    /// Every helper the window may name is in the table, so none is said
    /// by its program where a package holds it.
    #[test]
    fn every_helper_is_in_the_table() {
        for program in include_str!("../../../tools/package/programs")
            .lines()
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
        {
            assert!(
                installer_in(Packaging::Linux { git: false }, program).is_some(),
                "{program} is not in tools/package/packages"
            );
        }
    }
}
