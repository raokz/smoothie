use std::cmp::Ordering;

use crate::vercmp::vercmp;

const VERSION_MARKS: [char; 3] = ['<', '>', '='];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bound {
    Any,
    Less,
    AtMost,
    Equal,
    AtLeast,
    Greater,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Relation<'text> {
    pub name: &'text str,
    pub bound: Bound,
    pub version: &'text str,
}

impl<'text> Relation<'text> {
    #[must_use]
    pub fn of(entry: &'text str) -> Relation<'text> {
        let Some(at) = entry.find(VERSION_MARKS) else {
            return Relation {
                name: entry,
                bound: Bound::Any,
                version: "",
            };
        };
        let (name, rest) = entry.split_at(at);
        let (bound, marks) = match rest.as_bytes() {
            [b'<', b'=', ..] => (Bound::AtMost, 2),
            [b'>', b'=', ..] => (Bound::AtLeast, 2),
            [b'<', ..] => (Bound::Less, 1),
            [b'>', ..] => (Bound::Greater, 1),
            _ => (Bound::Equal, 1),
        };
        Relation {
            name,
            bound,
            version: &rest[marks..],
        }
    }

    #[must_use]
    pub fn allows(self, version: &str) -> bool {
        let order = vercmp(version, self.version);
        match self.bound {
            Bound::Any => true,
            Bound::Less => order == Ordering::Less,
            Bound::AtMost => order != Ordering::Greater,
            Bound::Equal => order == Ordering::Equal,
            Bound::AtLeast => order != Ordering::Less,
            Bound::Greater => order == Ordering::Greater,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_splits_into_name_bound_and_version() {
        assert_eq!(
            Relation::of("proton-ge-custom=GE.Proton11_17"),
            Relation {
                name: "proton-ge-custom",
                bound: Bound::Equal,
                version: "GE.Proton11_17",
            }
        );
        assert_eq!(Relation::of("proton").name, "proton");
        assert_eq!(Relation::of("proton").bound, Bound::Any);
        let at_least = Relation::of("libfoo>=2");
        assert_eq!(
            (at_least.name, at_least.bound, at_least.version),
            ("libfoo", Bound::AtLeast, "2")
        );
        assert_eq!(Relation::of("libfoo<=2").bound, Bound::AtMost);
        assert_eq!(Relation::of("libfoo<2").bound, Bound::Less);
        assert_eq!(Relation::of("libfoo>2").bound, Bound::Greater);
    }

    #[test]
    fn a_bound_allows_only_the_versions_inside_it() {
        assert!(Relation::of("libfoo").allows("1-1"));
        assert!(Relation::of("libfoo>=1.94").allows("1.94.9-2"));
        assert!(!Relation::of("libfoo<1.90").allows("1.94.9-2"));
        assert!(Relation::of("libfoo=2-64").allows("2-64"));
        assert!(!Relation::of("libfoo>2-64").allows("2-64"));
        assert!(Relation::of("libfoo<=2-64").allows("2-64"));
    }
}
