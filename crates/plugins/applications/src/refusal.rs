//! Why a package manager does not do what it is asked, read in what it
//! says of it: the packages in the way, which the review names, else its
//! own words. Each was seen in a system of its own (`tools/test/packages.sh`),
//! asked in English (`LC_ALL=C`).

use std::cmp::Ordering;

use crate::package::is_name;
use crate::system::Manager;
use crate::system::Manager::{Apt, Dnf, Pacman};

/// Why a package is not installed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// It is not there beside these packages.
    Beside(Vec<String>),
    /// In the manager's words.
    Says(String),
}

/// The most lines of a manager's words that are told.
const TOLD: usize = 6;
/// The same, where nothing says which lines tell why: what went wrong is
/// at the end.
const END: usize = 4;

/// Why `manager`, asked as the user, said no to installing a package:
/// `said` is what it answered, `errors` what it wrote beside. `None` where
/// that is the user's question alone, which root's is not: it may not ask,
/// it did not read the file's name as one, or a list could not be fetched.
pub fn of_install(manager: Manager, said: &str, errors: &str) -> Option<Refusal> {
    let both = [said, errors].join("\n");
    let asks_otherwise = [
        "Permission denied",
        "superuser privileges",
        "Unsupported file",
        "No match for argument",
    ];
    if asks_otherwise.iter().any(|one| both.contains(one)) {
        return None;
    }
    match manager {
        Apt => {
            let removed = after(said, "The following packages will be REMOVED:");
            let removed = names(removed.flat_map(str::split_whitespace));
            if errors.contains("remove is disabled") && !removed.is_empty() {
                return Some(Refusal::Beside(removed));
            }
        }
        // Any other failure is of a list of packages it did not get.
        Dnf if !both.contains("Failed to resolve the transaction") => return None,
        Dnf | Pacman => {}
    }
    Some(Refusal::Says(why(manager, &both))).filter(|one| *one != Refusal::Says(String::new()))
}

/// The lines of `text` after the one that ends with `head`, as far as they
/// stand below it.
fn after<'a>(text: &'a str, head: &str) -> impl Iterator<Item = &'a str> {
    text.lines()
        .skip_while(move |line| !line.ends_with(head))
        .skip(1)
        .take_while(|line| line.starts_with(' '))
}

/// Those of `all` that are packages' names, each once and in order, less
/// what each is built for (`garden:amd64`).
fn names<'a>(all: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut out: Vec<String> = all
        .filter_map(|one| one.split(':').next())
        .filter(|one| is_name(one))
        .map(str::to_owned)
        .collect();
    out.sort();
    out.dedup();
    out
}

/// What in `text`, all that `manager` said, tells why it did not do it:
/// the packages it misses or that stand against each other, else its end.
pub fn why(manager: Manager, text: &str) -> String {
    let told: Vec<&str> = match manager {
        Apt => after(text, "packages have unmet dependencies:").collect(),
        Dnf => text
            .lines()
            .skip_while(|line| !line.trim_start().starts_with("Problem"))
            // What follows is for whoever types commands.
            .take_while(|line| !line.starts_with("You can try") && !line.starts_with('('))
            .collect(),
        Pacman => text
            .lines()
            .filter_map(|line| line.strip_prefix(":: "))
            // No question of its own: there was nobody to answer.
            .filter(|line| !line.ends_with(']') && !line.ends_with("..."))
            .filter(|line| {
                ["unable to satisfy", "breaks dependency", "in conflict"]
                    .iter()
                    .any(|one| line.contains(one))
            })
            .collect(),
    };
    let told: Vec<&str> = told
        .into_iter()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .take(TOLD)
        .collect();
    if !told.is_empty() {
        return told.join("\n");
    }
    let all: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    all[all.len().saturating_sub(END)..].join("\n")
}

/// The packages that need the one `manager` was asked to remove, by what it
/// said of it.
pub fn needed_by(manager: Manager, said: &str) -> Vec<String> {
    names(said.lines().filter_map(|line| match manager {
        // ` kite depends on garden (>= 2).`
        Apt => {
            let mut words = line.strip_prefix(' ')?.split(' ');
            let who = words.next()?;
            matches!(words.next()?, "depends" | "pre-depends").then_some(who)
        }
        // `garden >= 2 is needed by (installed) kite-1.0-1.noarch`
        Dnf => {
            let (_, who) = line.split_once(" is needed by (installed) ")?;
            who.rsplitn(3, '-').nth(2)
        }
        // `:: removing garden breaks dependency 'garden>=2' required by kite`
        Pacman => {
            let (_, who) = line.split_once(" breaks dependency ")?;
            who.rsplit(' ').next()
        }
    }))
}

/// What pacman says of a package (`-Qi`): its name, and what it stands for
/// and against.
#[derive(Debug, Default)]
struct Info<'a> {
    name: &'a str,
    version: &'a str,
    provides: Vec<&'a str>,
    conflicts: Vec<&'a str>,
}

/// Each package told in `text`, what pacman answers to `-Qi`.
fn infos(text: &str) -> Vec<Info<'_>> {
    text.split("\n\n")
        .map(|one| {
            let mut info = Info::default();
            for (key, value) in one.lines().filter_map(|line| line.split_once(" : ")) {
                let all = || value.split_whitespace().filter(|one| *one != "None");
                match key.trim_end() {
                    "Name" => info.name = value.trim(),
                    "Version" => info.version = value.trim(),
                    "Provides" => info.provides = all().collect(),
                    "Conflicts With" => info.conflicts = all().collect(),
                    _ => {}
                }
            }
            info
        })
        .filter(|info| is_name(info.name))
        .collect()
}

impl Info<'_> {
    /// Whether this package is what `wanted` names (`garden`, `garden>=2`),
    /// by its own name or one it stands for; `compare` says which of two
    /// versions is the later.
    fn is(&self, wanted: &str, compare: &impl Fn(&str, &str) -> Ordering) -> bool {
        let at = wanted.find(['<', '>', '=']).unwrap_or(wanted.len());
        let (name, rest) = wanted.split_at(at);
        let version = rest.trim_start_matches(['<', '>', '=']);
        let how = &rest[..rest.len() - version.len()];
        let holds = |its: &str| match (how, compare(its, version)) {
            (_, Ordering::Equal) => how.contains('='),
            (_, Ordering::Less) => how.contains('<'),
            (_, Ordering::Greater) => how.contains('>'),
        };
        if self.name == name && (how.is_empty() || holds(self.version)) {
            return true;
        }
        self.provides.iter().any(|one| {
            let (stands, its) = one
                .split_once('=')
                .map_or((*one, None), |(name, its)| (name, Some(its)));
            stands == name && (how.is_empty() || its.is_some_and(holds))
        })
    }
}

/// The packages installed (`there`, what pacman says of them all) that
/// cannot be beside the one of a file (`file`, what it says of that).
/// Asked what it would do with the file, pacman does not look at that.
pub fn conflicts(file: &str, there: &str, compare: impl Fn(&str, &str) -> Ordering) -> Vec<String> {
    let Some(new) = infos(file).into_iter().next() else {
        return Vec::new();
    };
    names(
        infos(there)
            .iter()
            // The version it takes the place of is in nobody's way.
            .filter(|one| one.name != new.name)
            .filter(|one| {
                (new.conflicts.iter()).any(|wanted| one.is(wanted, &compare))
                    || (one.conflicts.iter()).any(|wanted| new.is(wanted, &compare))
            })
            .map(|one| one.name),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn says(text: &str) -> Refusal {
        Refusal::Says(text.to_owned())
    }

    /// As apt 2.6 and 3.0, dnf 5.4 and pacman 7.1 print it.
    #[test]
    fn why_a_package_is_not_installed_is_read() {
        let head = "Reading package lists...\nSome packages could not be installed.\n\
            The following information may help to resolve the situation:\n\n";
        let unmet = format!(
            "{head}The following packages have unmet dependencies:\n \
             proof : Depends: seeds (>= 9) but it is not installable\n         \
             Depends: libc6 (>= 99) but 2.41-12 is to be installed\n"
        );
        let errors = "E: Unable to correct problems, you have held broken packages.\n\
            E: The following information from --solver 3.0 may provide additional context:\n   \
            Unable to satisfy dependencies. Reached two conflicting decisions:\n";
        assert_eq!(
            of_install(Apt, &unmet, errors),
            Some(says(
                "proof : Depends: seeds (>= 9) but it is not installable\n\
                 Depends: libc6 (>= 99) but 2.41-12 is to be installed"
            ))
        );
        let removed = "The following packages will be REMOVED:\n  kite weeds:amd64\n\
            The following NEW packages will be installed:\n  proof\n";
        let errors = "E: Packages need to be removed but remove is disabled.\n";
        assert_eq!(
            of_install(Apt, removed, errors),
            Some(Refusal::Beside(vec!["kite".into(), "weeds".into()]))
        );
        assert_eq!(
            of_install(
                Apt,
                "",
                "E: Unmet dependencies. Try 'apt --fix-broken install'"
            ),
            Some(says(
                "E: Unmet dependencies. Try 'apt --fix-broken install'"
            ))
        );

        let errors = "Repositories loaded.\nFailed to resolve the transaction:\n\
            Problem: conflicting requests\n  - nothing provides seeds >= 9 needed by \
            proof-1.0-1.noarch from @commandline\nYou can try to add to command line:\n  \
            --skip-broken to skip uninstallable packages\n";
        assert_eq!(
            of_install(Dnf, "", errors),
            Some(says(
                "Problem: conflicting requests\n\
                 - nothing provides seeds >= 9 needed by proof-1.0-1.noarch from @commandline"
            ))
        );
        // The helper's, which dnf 4 answers.
        let four = "Error: \n Problem: conflicting requests\n  - nothing provides seeds\n\
            (try to add '--skip-broken' to skip uninstallable packages)\n";
        assert_eq!(
            why(Dnf, four),
            "Problem: conflicting requests\n- nothing provides seeds"
        );

        assert_eq!(
            of_install(
                Pacman,
                ":: unable to satisfy dependency 'seeds>=9' required by proof\n",
                "error: failed to prepare transaction (could not satisfy dependencies)\n"
            ),
            Some(says(
                "unable to satisfy dependency 'seeds>=9' required by proof"
            ))
        );
        assert_eq!(
            why(
                Pacman,
                ":: Proceed with installation? [Y/n]\nerror: failed to commit transaction \
                 (conflicting files)\nproof: /usr/bin/kite exists in filesystem\n\
                 Errors occurred, no packages were upgraded.\n"
            ),
            ":: Proceed with installation? [Y/n]\nerror: failed to commit transaction \
             (conflicting files)\nproof: /usr/bin/kite exists in filesystem\n\
             Errors occurred, no packages were upgraded."
        );
    }

    /// What is no answer about the package refuses none.
    #[test]
    fn a_question_only_a_user_is_refused_is_no_refusal() {
        for (manager, errors) in [
            (
                Dnf,
                "Error: This command has to be run with superuser privileges (under the root \
                 user on most systems).",
            ),
            (
                Dnf,
                "Failed to download metadata (baseurl: \"https://example.org\")",
            ),
            (
                Dnf,
                "No match for argument: /x/a[1].rpm\nFailed to resolve the transaction:",
            ),
            (Apt, "E: Unsupported file /x/garden given on commandline"),
            (
                Apt,
                "E: Opening /etc/apt/sources.list.d/a.list - ifstream::ifstream (13: Permission \
                 denied)\nE: The list of sources could not be read.",
            ),
            (Pacman, ""),
        ] {
            assert_eq!(of_install(manager, "", errors), None, "{errors}");
        }
    }

    #[test]
    fn who_needs_a_package_is_read() {
        let apt = "dpkg: dependency problems prevent removal of garden:\n \
            kite depends on garden (>= 1.0).\n tree:amd64 pre-depends on garden.\n\n\
            dpkg: error processing package garden (--remove):\n \
            dependency problems - not removing\n";
        assert_eq!(needed_by(Apt, apt), ["kite", "tree"]);
        let dnf = "error: Failed dependencies:\n\
            \tgarden >= 1.0 is needed by (installed) kite-sky-1.0-1.noarch\n\
            \tgarden is needed by (installed) kite-sky-1.0-1.noarch\n\
            \t/usr/bin/garden is needed by (installed) tree-2.3.1-2.fc45.x86_64\n";
        assert_eq!(needed_by(Dnf, dnf), ["kite-sky", "tree"]);
        let pacman = ":: removing garden breaks dependency 'garden>=1.0' required by kite\n";
        assert_eq!(needed_by(Pacman, pacman), ["kite"]);
        let essential = "dpkg: error processing package bash (--remove):\n \
            this is an essential package; it should not be removed\n";
        assert_eq!(needed_by(Apt, essential), Vec::<String>::new());
        assert!(why(Apt, essential).contains("essential package"));
    }

    /// Either of two may say that it stands against the other, by its name
    /// or one it stands for, and by its version.
    #[test]
    fn what_stands_against_a_package_is_found() {
        let info = |name: &str, version: &str, provides: &str, conflicts: &str| {
            format!(
                "Name            : {name}\nVersion         : {version}\n\
                 Description     : a : proof\nProvides        : {provides}\n\
                 Depends On      : glibc  bash\nConflicts With  : {conflicts}\n"
            )
        };
        let compare = |a: &str, b: &str| a.cmp(b);
        let against = |new: &str, there: &[String]| conflicts(new, &there.join("\n"), compare);
        let there = [
            info("garden-git", "3", "garden=3", "garden  weeds"),
            info("kite", "1", "None", "None"),
            info("tree", "2", "forest", "None"),
        ];
        let new = |conflicts| info("garden", "2", "None", conflicts);
        assert_eq!(against(&new("None"), &there), ["garden-git"]);
        let others = &there[1..];
        assert!(against(&new("None"), others).is_empty());
        assert_eq!(against(&new("kite  forest"), others), ["kite", "tree"]);
        assert_eq!(against(&new("kite<2"), others), ["kite"]);
        assert!(against(&new("kite<1"), others).is_empty());
        assert_eq!(against(&new("kite>=1"), others), ["kite"]);
        // No version is told of what it stands for.
        assert!(against(&new("forest>1"), others).is_empty());
        // Of what it takes the place of, nothing is in its way.
        let before = [info("garden", "1", "plants", "None")];
        assert!(against(&new("plants"), &before).is_empty());
        assert!(against("", &before).is_empty());
    }
}
