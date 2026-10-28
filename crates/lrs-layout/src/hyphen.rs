use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

const PATTERNS: &str = include_str!("../../../assets/hyphen/hyphen-en-us.tex");

#[derive(Clone, Debug, Default)]
struct Node {
    children: [u32; 27],
    weights: Option<Box<[u8]>>,
}

const DOT: usize = 26;

fn char_index(c: char) -> Option<usize> {
    match c {
        'a'..='z' => Some(c as usize - 'a' as usize),
        '.' => Some(DOT),
        _ => None,
    }
}

/// Liang hyphenation with the public-domain English patterns.
pub struct Hyphenator {
    nodes: Vec<Node>,
    exceptions: HashMap<String, Vec<usize>>,
    cache: RefCell<HashMap<String, Rc<Vec<usize>>>>,
    left_min: usize,
    right_min: usize,
}

impl Hyphenator {
    pub fn english() -> Self {
        let mut h = Self {
            nodes: vec![Node::default()],
            exceptions: HashMap::new(),
            cache: RefCell::new(HashMap::new()),
            left_min: 2,
            right_min: 3,
        };
        let mut rest = PATTERNS;
        while let Some(pos) = rest.find('\\') {
            rest = &rest[pos + 1..];
            let name_end = rest
                .find(|c: char| !c.is_ascii_alphabetic())
                .unwrap_or(rest.len());
            let name = &rest[..name_end];
            rest = &rest[name_end..];
            let Some(open) = rest.find('{') else { break };
            // Find the matching closing brace.
            let mut depth = 0;
            let mut end = None;
            for (i, c) in rest[open..].char_indices() {
                match c {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            end = Some(open + i);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            let Some(end) = end else { break };
            let body = &rest[open + 1..end];
            match name {
                "patterns" => h.load_patterns(body),
                "hyphenation" => h.load_exceptions(body),
                _ => {}
            }
            rest = &rest[end + 1..];
        }
        h
    }

    fn load_patterns(&mut self, body: &str) {
        for line in body.lines() {
            let line = line.split('%').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            for pat in line.split_whitespace() {
                self.insert_pattern(pat);
            }
        }
    }

    fn insert_pattern(&mut self, pat: &str) {
        let mut letters = Vec::new();
        let mut weights = vec![0u8; 0];
        for c in pat.chars() {
            if let Some(d) = c.to_digit(10) {
                if weights.is_empty() {
                    weights.push(0);
                }
                let idx = letters.len();
                while weights.len() <= idx {
                    weights.push(0);
                }
                weights[idx] = weights[idx].max(d as u8);
            } else if let Some(idx) = char_index(c) {
                letters.push(idx);
                if weights.len() < letters.len() + 1 {
                    weights.push(0);
                }
            }
        }
        while weights.len() < letters.len() + 1 {
            weights.push(0);
        }
        let mut node = 0usize;
        for idx in letters {
            let next = self.nodes[node].children[idx];
            if next == 0 {
                let new = self.nodes.len() as u32;
                self.nodes.push(Node::default());
                self.nodes[node].children[idx] = new;
                node = new as usize;
            } else {
                node = next as usize;
            }
        }
        let existing = self.nodes[node].weights.take();
        let merged = match existing {
            Some(old) => {
                let mut old = old.into_vec();
                for (i, w) in weights.iter().enumerate() {
                    if old.len() <= i {
                        old.push(*w);
                    } else {
                        old[i] = old[i].max(*w);
                    }
                }
                old
            }
            None => weights,
        };
        self.nodes[node].weights = Some(merged.into_boxed_slice());
    }

    fn load_exceptions(&mut self, body: &str) {
        for word in body.split_whitespace() {
            let word = word.trim();
            if !word.contains('-') {
                continue;
            }
            let mut positions = Vec::new();
            let mut letters = String::new();
            for c in word.chars() {
                if c == '-' {
                    positions.push(letters.chars().count());
                } else if c.is_alphabetic() {
                    letters.push(c.to_ascii_lowercase());
                }
            }
            self.exceptions.insert(letters, positions);
        }
    }

    /// Return character indices after which the word may be broken.
    pub fn hyphenate(&self, word: &str) -> Vec<usize> {
        if word.chars().count() < self.left_min + self.right_min + 1 {
            return Vec::new();
        }
        if !word.chars().all(|c| c.is_ascii_alphabetic()) {
            return Vec::new();
        }
        let lower = word.to_ascii_lowercase();
        if let Some(cached) = self.cache.borrow().get(&lower) {
            return cached.as_ref().clone();
        }
        let result = if let Some(exc) = self.exceptions.get(&lower) {
            exc.clone()
        } else {
            self.compute(&lower)
        };
        self.cache
            .borrow_mut()
            .insert(lower, Rc::new(result.clone()));
        result
    }

    fn compute(&self, word: &str) -> Vec<usize> {
        let padded: Vec<char> = format!(".{word}.").chars().collect();
        let mut scores = vec![0u8; padded.len() + 1];
        for start in 0..padded.len() {
            let mut node = 0usize;
            for i in start..padded.len() {
                let Some(idx) = char_index(padded[i]) else {
                    break;
                };
                let next = self.nodes[node].children[idx];
                if next == 0 {
                    break;
                }
                node = next as usize;
                if let Some(weights) = &self.nodes[node].weights {
                    for (j, w) in weights.iter().enumerate() {
                        let at = start + j;
                        if at < scores.len() {
                            scores[at] = scores[at].max(*w);
                        }
                    }
                }
            }
        }
        let len = word.chars().count();
        let mut out = Vec::new();
        for k in 0..len.saturating_sub(1) {
            // scores are boundary weights: boundary 0 is before the first
            // character of the padded word, so the boundary after word
            // character k (which sits at padded index k + 1) is k + 1.
            if scores[k + 1] % 2 == 1 {
                // `k` is already the number of characters to the left of
                // the boundary.
                let left = k;
                let right = len - k;
                if left >= self.left_min && right >= self.right_min {
                    out.push(k);
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_patterns() {
        let h = Hyphenator::english();
        let w = h.hyphenate("hyphenation");
        assert!(w.len() >= 2, "hyphenation: {w:?}");
        let w = h.hyphenate("extraordinary");
        assert!(!w.is_empty(), "extraordinary: {w:?}");
        assert!(h.hyphenate("cat").is_empty());
    }
}
