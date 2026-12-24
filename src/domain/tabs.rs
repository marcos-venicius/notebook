//! The open notes, a tab each, and which one is on screen (FR-27). Adapted
//! from csview's tabs.

/// One tab.
#[derive(Debug)]
pub struct Tab<T> {
    id: u64,
    /// The note it holds.
    pub content: T,
}

impl<T> Tab<T> {
    /// What the page knows this tab by, for as long as it lives: never
    /// reused, and the same wherever the tab moves to.
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }
}

/// Every tab, in the order of the strip. Never empty.
#[derive(Debug)]
pub struct Tabs<T> {
    list: Vec<Tab<T>>,
    active: usize,
    next_id: u64,
}

impl<T> Tabs<T> {
    /// One tab, holding `content`.
    #[must_use]
    pub fn new(content: T) -> Self {
        Self {
            list: vec![Tab { id: 1, content }],
            active: 0,
            next_id: 2,
        }
    }

    /// The tab on screen.
    #[must_use]
    pub fn active(&self) -> &Tab<T> {
        &self.list[self.active]
    }

    /// Every tab, in order.
    pub fn iter(&self) -> impl Iterator<Item = &Tab<T>> {
        self.list.iter()
    }

    /// What the tab `id` holds.
    #[must_use]
    pub fn get(&self, id: u64) -> Option<&T> {
        self.place(id).map(|at| &self.list[at].content)
    }

    /// What the tab `id` holds, to change it.
    pub fn get_mut(&mut self, id: u64) -> Option<&mut T> {
        self.place(id).map(|at| &mut self.list[at].content)
    }

    /// Adds a tab at the end and shows it. Gives its id.
    pub fn add(&mut self, content: T) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.list.push(Tab { id, content });
        self.active = self.list.len() - 1;
        id
    }

    /// Shows the tab `id`.
    pub fn select(&mut self, id: u64) {
        if let Some(at) = self.place(id) {
            self.active = at;
        }
    }

    /// Moves the tab `id` to the place `to`, or to the end when there is no
    /// such place. The tab on screen stays on screen.
    pub fn move_to(&mut self, id: u64, to: usize) {
        let shown = self.active().id;
        if let Some(from) = self.place(id) {
            let tab = self.list.remove(from);
            self.list.insert(to.min(self.list.len()), tab);
            self.select(shown);
        }
    }

    /// Closes the tab `id`. When it was on screen, the one that takes its
    /// place is shown, or the new last one. The last tab of all leaves one
    /// that holds `empty`.
    pub fn close(&mut self, id: u64, empty: impl FnOnce() -> T) {
        let Some(at) = self.place(id) else {
            return;
        };
        let shown = self.active().id;
        if self.list.len() == 1 {
            self.add(empty());
        }
        self.list.remove(at);
        self.active = at.min(self.list.len() - 1);
        self.select(shown);
    }

    fn place(&self, id: u64) -> Option<usize> {
        self.list.iter().position(|tab| tab.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tabs holding `a`, `b`, `c`…, with ids 1, 2, 3…, the last one shown.
    fn tabs(names: &str) -> Tabs<char> {
        let mut names = names.chars();
        let mut tabs = Tabs::new(names.next().unwrap());
        for name in names {
            tabs.add(name);
        }
        tabs
    }

    /// The tabs in order, the one on screen in capitals.
    fn shown(tabs: &Tabs<char>) -> String {
        tabs.iter()
            .map(|tab| {
                if tab.id() == tabs.active().id() {
                    tab.content.to_ascii_uppercase()
                } else {
                    tab.content
                }
            })
            .collect()
    }

    #[test]
    fn a_new_tab_goes_to_the_end_and_is_shown() {
        let mut tabs = tabs("ab");
        assert_eq!(shown(&tabs), "aB");
        tabs.select(1);
        assert_eq!(tabs.add('c'), 3);
        assert_eq!(shown(&tabs), "abC");
    }

    #[test]
    fn tabs_are_reached_by_id() {
        let mut tabs = tabs("ab");
        assert_eq!(tabs.get(1), Some(&'a'));
        *tabs.get_mut(2).unwrap() = 'z';
        assert_eq!(tabs.get(2), Some(&'z'));
        assert_eq!(tabs.get(9), None);
        assert_eq!(tabs.get_mut(9), None);
    }

    #[test]
    fn selecting() {
        let mut tabs = tabs("abc");
        tabs.select(2);
        assert_eq!(shown(&tabs), "aBc");
        tabs.select(9);
        assert_eq!(shown(&tabs), "aBc");
    }

    #[test]
    fn moving_keeps_the_tab_on_screen() {
        let mut tabs = tabs("abc");
        tabs.move_to(1, 2);
        assert_eq!(shown(&tabs), "bCa");
        tabs.move_to(3, 0);
        assert_eq!(shown(&tabs), "Cba");
        tabs.move_to(3, 99);
        assert_eq!(shown(&tabs), "baC");
        tabs.move_to(9, 0);
        assert_eq!(shown(&tabs), "baC");
    }

    #[test]
    fn closing_shows_the_tab_that_takes_the_place() {
        let mut tabs = tabs("abcd");
        tabs.select(2);
        tabs.close(2, || 'x');
        assert_eq!(shown(&tabs), "aCd");
        tabs.close(1, || 'x');
        assert_eq!(shown(&tabs), "Cd");
        tabs.close(4, || 'x');
        assert_eq!(shown(&tabs), "C");
        tabs.close(9, || 'x');
        assert_eq!(shown(&tabs), "C");
    }

    #[test]
    fn closing_the_last_place_shows_the_new_last() {
        let mut tabs = tabs("abc");
        tabs.close(3, || 'x');
        assert_eq!(shown(&tabs), "aB");
    }

    #[test]
    fn closing_the_only_tab_leaves_an_empty_one() {
        let mut tabs = tabs("a");
        tabs.close(1, || 'x');
        assert_eq!(shown(&tabs), "X");
        assert_eq!(tabs.active().id(), 2, "another tab");
    }
}
