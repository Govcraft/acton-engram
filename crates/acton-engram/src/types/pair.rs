/// Two different things, in order, so that each pair has one form.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pair<K> {
    first: K,
    second: K,
}

impl<K: Ord> Pair<K> {
    /// Joins two things, or returns `None` if they are the same one.
    pub fn new(a: K, b: K) -> Option<Self> {
        match a.cmp(&b) {
            core::cmp::Ordering::Less => Some(Self {
                first: a,
                second: b,
            }),
            core::cmp::Ordering::Equal => None,
            core::cmp::Ordering::Greater => Some(Self {
                first: b,
                second: a,
            }),
        }
    }

    pub const fn first(&self) -> &K {
        &self.first
    }

    pub const fn second(&self) -> &K {
        &self.second
    }

    pub fn into_ends(self) -> (K, K) {
        (self.first, self.second)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn order_does_not_matter_and_nothing_pairs_with_itself() {
        assert_eq!(Pair::new(1, 2), Pair::new(2, 1));
        assert_eq!(Pair::new(1, 1), None);
    }
}
