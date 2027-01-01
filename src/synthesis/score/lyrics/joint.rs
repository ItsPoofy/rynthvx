use std::{collections::HashMap, fs::File, io::Read, path::Path};

#[derive(Clone, Copy)]
enum Backoff {
    None,
    Prior,
    Uniform,
}

#[derive(Debug, Default)]
pub(in crate::synthesis) struct Joint {
    keys: HashMap<String, Vec<usize>>,
    phones: Vec<Vec<String>>,
    priors: Vec<f64>,
    edges: HashMap<(usize, usize), f64>,
    width: usize,
}

impl Joint {
    pub(in crate::synthesis) fn load(path: &Path) -> Option<Self> {
        const LIMIT: usize = 8 * 1024 * 1024;
        let mut bytes = Vec::new();
        File::open(path).ok()?.take(LIMIT as u64 + 1).read_to_end(&mut bytes).ok()?;
        if bytes.len() > LIMIT { return None; }
        let mut input = Input(bytes.strip_prefix(b"\xff\xff\xff\xff$\x01\x01")?);
        let width = input.count()?;
        let output = input.count()?;
        let nodes = input.count()?;
        let edges = input.count()?;
        if !(1..=8).contains(&width) || !(1..=8).contains(&output)
            || !(1..=65_536).contains(&nodes) || !(1..=524_288).contains(&edges)
        {
            return None;
        }
        let mut model = Self { width, ..Default::default() };
        let mut ids = HashMap::from([("#".to_owned(), 0)]);
        model.phones.push(Vec::new());
        model.priors.push(0.);
        input.table(nodes, |key, value, probability| {
            if key == "#" { return Some(()); }
            let spelling = key.replace('$', "");
            let phones = if value == "#" { Vec::new() } else {
                value.split('$').map(str::to_owned).collect()
            };
            if spelling.is_empty() || spelling.chars().count() > width
                || phones.len() > output || phones.iter().any(String::is_empty)
            {
                return None;
            }
            let id = model.phones.len();
            if ids.insert(format!("{key},{value}"), id).is_some() { return None; }
            let choices = model.keys.entry(spelling).or_default();
            if choices.len() >= 64 { return None; }
            choices.push(id);
            model.phones.push(phones);
            model.priors.push(f64::from(probability).ln());
            Some(())
        })?;
        input.table(edges, |from, to, probability| {
            if let (Some(&a), Some(&b)) = (ids.get(from), ids.get(to)) {
                model.edges.insert((a, b), f64::from(probability).ln());
            }
            Some(())
        })?;
        input.0.is_empty().then_some(model)
    }

    pub(in crate::synthesis) fn predict(&self, word: &str) -> Option<Vec<String>> {
        self.decode(word, false)
    }

    pub(super) fn approximate(&self, word: &str) -> Option<Vec<String>> {
        let offsets: Vec<_> = word.char_indices().map(|(i, _)| i)
            .chain(std::iter::once(word.len())).collect();
        let count = offsets.len().checked_sub(1)?;
        if !(1..=64).contains(&count) { return None; }
        if let Some(exact) = self.predict(word) { return Some(exact); }
        let mut retained = vec![false; count];
        for i in 0..count {
            for end in i + 1..=(i + self.width).min(count) {
                if self.keys.contains_key(&word[offsets[i]..offsets[end]]) {
                    retained[i..end].fill(true);
                }
            }
        }
        let mut result = Vec::new();
        let mut start = 0;
        while start < count {
            if !retained[start] { start += 1; continue; }
            let end = retained[start..].iter().position(|keep| !keep).map_or(count, |i| start+i);
            let part = &word[offsets[start]..offsets[end]];
            let phones = self.predict(part).or_else(|| {
                // Prefer complete chunks with observed start and end transitions.
                let mut spans: Vec<Option<(usize, Vec<String>)>> = vec![None; end-start+1];
                spans[0] = Some((0, Vec::new()));
                for i in 0..end-start {
                    let Some((pieces, prefix)) = spans[i].clone() else { continue };
                    for j in i+1..=(i+16).min(end-start) {
                        if spans[j].as_ref().is_some_and(|(best, _)| *best <= pieces+1) { continue; }
                        if let Some(chunk) = self.predict(&word[offsets[start+i]..offsets[start+j]]) {
                            let mut phones = prefix.clone();
                            phones.extend(chunk);
                            spans[j] = Some((pieces+1, phones));
                        }
                    }
                }
                spans.pop().flatten().map(|(_, phones)| phones).or_else(|| self.decode(part, true))
            });
            if let Some(phones) = phones { result.extend(phones); }
            start = end;
        }
        (!result.is_empty()).then_some(result)
    }

    pub(super) fn decode(&self, word: &str, backoff: bool) -> Option<Vec<String>> {
        self.decode_with(word, if backoff { Backoff::Prior } else { Backoff::None })
    }

    pub(super) fn decode_uniform(&self, word: &str) -> Option<Vec<String>> {
        self.decode_with(word, Backoff::Uniform)
    }

    fn decode_with(&self, word: &str, backoff: Backoff) -> Option<Vec<String>> {
        if word.is_empty() || word.chars().take(65).count() > 64 { return None; }
        let offsets: Vec<_> = word.char_indices().map(|(i, _)| i)
            .chain(std::iter::once(word.len())).collect();
        let end = offsets.len() - 1;
        let mut paths = vec![Vec::new(); end + 1];
        paths[0].push((0., 0, 0, 0));
        let best = |rows: &[(f64, usize, usize, usize)], to: usize| {
            let scores = rows.iter().enumerate().filter_map(|(i, &(score, from, _, _))| {
                let transition = self.edges.get(&(from, to)).copied().or_else(|| match backoff {
                    Backoff::None => None,
                    Backoff::Prior => Some(self.priors[to] - 12.),
                    Backoff::Uniform => Some(-12.),
                })?;
                Some((score + transition, i))
            });
            if matches!(backoff, Backoff::Uniform) {
                scores.min_by(|a, b| b.0.total_cmp(&a.0))
            } else {
                scores.max_by(|a, b| a.0.total_cmp(&b.0))
            }
        };
        for i in 0..end {
            if paths[i].is_empty() { continue; }
            for j in i + 1..=(i + self.width).min(end) {
                let Some(ids) = self.keys.get(&word[offsets[i]..offsets[j]]) else { continue };
                for &id in ids {
                    if let Some((score, previous)) = best(&paths[i], id) {
                        paths[j].push((score, id, i, previous));
                    }
                }
            }
        }
        let (_, mut slot) = best(&paths[end], 0)?;
        let mut parts = Vec::new();
        let mut pos = end;
        while pos > 0 {
            let (_, id, prev, index) = paths[pos][slot];
            parts.push(&self.phones[id]);
            pos = prev;
            slot = index;
        }
        let phones: Vec<_> = parts.into_iter().rev().flatten().cloned().collect();
        (!phones.is_empty()).then_some(phones)
    }
}

struct Input<'a>(&'a [u8]);

impl<'a> Input<'a> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (value, rest) = self.0.split_first_chunk()?;
        self.0 = rest;
        Some(*value)
    }

    fn count(&mut self) -> Option<usize> {
        Some(u32::from_le_bytes(self.take()?) as usize)
    }

    fn text(&mut self) -> Option<&'a str> {
        let end = self.0.iter().take(256).position(|&x| x == 0)?;
        let text = std::str::from_utf8(&self.0[..end]).ok()?;
        self.0 = &self.0[end + 1..];
        (!text.is_empty()).then_some(text)
    }

    fn table(&mut self, mut size: usize, mut read: impl FnMut(&str, &str, f32) -> Option<()>) -> Option<()> {
        while size > 0 {
            let key = self.text()?;
            let count = usize::from(u16::from_le_bytes(self.take()?));
            size = size.checked_sub(count + 1)?;
            for _ in 0..count {
                let value = self.text()?;
                let p = f32::from_le_bytes(self.take()?);
                if !(0. < p && p <= 1.) { return None; }
                read(key, value, p)?;
            }
        }
        Some(())
    }
}
