//! The names of notes (FR-32).

/// The extension of every note's file.
pub const EXTENSION: &str = "md";

/// The first name that is not `taken`: `base`, `base 2`, `base 3` and so on.
pub fn first_free(base: &str, taken: impl Fn(&str) -> bool) -> String {
    let mut name = base.to_owned();
    let mut number = 2_u64;
    while taken(&name) {
        name = format!("{base} {number}");
        number += 1;
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lowest_number_free() {
        let free = |taken: &[&str]| first_free("Untitled", |name| taken.contains(&name));
        assert_eq!(free(&[]), "Untitled");
        assert_eq!(free(&["Untitled"]), "Untitled 2");
        assert_eq!(free(&["Untitled", "Untitled 2"]), "Untitled 3");
        assert_eq!(free(&["Untitled", "Untitled 3"]), "Untitled 2");
        assert_eq!(free(&["Untitled 2"]), "Untitled");
    }
}
