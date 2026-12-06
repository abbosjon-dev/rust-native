//! Ilova mantig'i: UI'siz, platformasiz, to'liq test qilingan.

use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
    pub id: u64,
    pub title: String,
    pub done: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    Active,
    Done,
}

impl Filter {
    pub const OPTIONS: [(Filter, &'static str); 3] = [
        (Filter::All, "Hammasi"),
        (Filter::Active, "Faol"),
        (Filter::Done, "Bajarilgan"),
    ];

    pub fn matches(self, task: &Task) -> bool {
        match self {
            Filter::All => true,
            Filter::Active => !task.done,
            Filter::Done => task.done,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitleError {
    Empty,
    TooLong,
}

impl fmt::Display for TitleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TitleError::Empty => write!(f, "Vazifa nomini yozing"),
            TitleError::TooLong => write!(f, "Nom {} belgidan oshmasin", Tasks::MAX_TITLE),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tasks {
    items: Vec<Task>,
    next_id: u64,
}

impl Tasks {
    pub const MAX_TITLE: usize = 200;
    const FORMAT: &'static str = "vazifa/1";

    pub fn validate(title: &str) -> Result<&str, TitleError> {
        let title = title.trim();
        if title.is_empty() {
            Err(TitleError::Empty)
        } else if title.chars().count() > Self::MAX_TITLE {
            Err(TitleError::TooLong)
        } else {
            Ok(title)
        }
    }

    pub fn add(&mut self, title: &str) -> Result<u64, TitleError> {
        let title = Self::validate(title)?.to_owned();
        let id = self.next_id;
        self.next_id += 1;
        self.items.push(Task {
            id,
            title,
            done: false,
        });
        Ok(id)
    }

    fn find_mut(&mut self, id: u64) -> Option<&mut Task> {
        self.items.iter_mut().find(|t| t.id == id)
    }

    /// Holatni almashtiradi. Topilmasa `false`.
    pub fn toggle(&mut self, id: u64) -> bool {
        self.find_mut(id).map(|t| t.done = !t.done).is_some()
    }

    pub fn rename(&mut self, id: u64, title: &str) -> Result<(), TitleError> {
        let title = Self::validate(title)?.to_owned();
        if let Some(t) = self.find_mut(id) {
            t.title = title;
        }
        Ok(())
    }

    pub fn remove(&mut self, id: u64) -> bool {
        let before = self.items.len();
        self.items.retain(|t| t.id != id);
        self.items.len() != before
    }

    /// Vazifani olib tashlaydi va uni o'rni bilan qaytaradi ("Qaytarish" uchun).
    pub fn take(&mut self, id: u64) -> Option<(usize, Task)> {
        let index = self.items.iter().position(|t| t.id == id)?;
        Some((index, self.items.remove(index)))
    }

    /// Bajarilganlarni olib tashlaydi va ularni o'rinlari bilan qaytaradi.
    pub fn take_done(&mut self) -> Vec<(usize, Task)> {
        let mut taken = Vec::new();
        let mut index = 0;
        self.items.retain(|t| {
            let keep = !t.done;
            if !keep {
                taken.push((index, t.clone()));
            }
            index += 1;
            keep
        });
        taken
    }

    /// Olib tashlangan vazifani avvalgi joyiga qaytaradi (ID band bo'lsa — hech narsa qilmaydi).
    pub fn restore(&mut self, index: usize, task: Task) {
        if self.get(task.id).is_some() {
            return;
        }
        self.next_id = self.next_id.max(task.id + 1);
        let index = index.min(self.items.len());
        self.items.insert(index, task);
    }

    /// Bir nechta vazifani qaytaradi (`take_done` natijasi).
    pub fn restore_all(&mut self, taken: Vec<(usize, Task)>) {
        for (index, task) in taken {
            self.restore(index, task);
        }
    }

    /// Bajarilganlik ulushi: 0.0 – 1.0.
    pub fn progress(&self) -> f32 {
        if self.items.is_empty() {
            0.0
        } else {
            self.done_count() as f32 / self.items.len() as f32
        }
    }

    pub fn clear_done(&mut self) -> usize {
        let before = self.items.len();
        self.items.retain(|t| !t.done);
        before - self.items.len()
    }

    /// Hammasi bajarilgan bo'lsa — hammasini faol qiladi, aks holda hammasini bajarilgan.
    pub fn toggle_all(&mut self) {
        let target = !self.all_done();
        for t in &mut self.items {
            t.done = target;
        }
    }

    pub fn all_done(&self) -> bool {
        !self.items.is_empty() && self.items.iter().all(|t| t.done)
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn active_count(&self) -> usize {
        self.items.iter().filter(|t| !t.done).count()
    }

    pub fn done_count(&self) -> usize {
        self.items.len() - self.active_count()
    }

    pub fn get(&self, id: u64) -> Option<&Task> {
        self.items.iter().find(|t| t.id == id)
    }

    pub fn visible(&self, filter: Filter) -> Vec<Task> {
        self.items
            .iter()
            .filter(|t| filter.matches(t))
            .cloned()
            .collect()
    }

    /// Oddiy matnli format: `id<TAB>0|1<TAB>nom`, maxsus belgilar ekranlanadi.
    pub fn serialize(&self) -> String {
        let mut out = String::from(Self::FORMAT);
        for t in &self.items {
            out.push('\n');
            out.push_str(&format!(
                "{}\t{}\t{}",
                t.id,
                u8::from(t.done),
                escape(&t.title)
            ));
        }
        out
    }

    /// Buzilgan qatorlar tashlab yuboriladi; format umuman tanilmasa — `None`.
    pub fn parse(data: &str) -> Option<Tasks> {
        let mut lines = data.lines();
        if lines.next()? != Self::FORMAT {
            return None;
        }
        let mut tasks = Tasks::default();
        for line in lines {
            let mut parts = line.splitn(3, '\t');
            let (Some(id), Some(done), Some(title)) = (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            let title = unescape(title);
            let (Ok(id), Ok(title)) = (id.parse::<u64>(), Self::validate(&title)) else {
                continue;
            };
            if tasks.get(id).is_some() {
                continue;
            }
            tasks.items.push(Task {
                id,
                title: title.to_owned(),
                done: done == "1",
            });
            tasks.next_id = tasks.next_id.max(id + 1);
        }
        Some(tasks)
    }
}

fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c => out.push(c),
        }
    }
    out
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_validates_and_trims() {
        let mut t = Tasks::default();
        assert_eq!(t.add("   "), Err(TitleError::Empty));
        assert_eq!(t.add(&"x".repeat(201)), Err(TitleError::TooLong));
        assert!(
            t.add(&"ў".repeat(200)).is_ok(),
            "uzunlik baytda emas, belgida"
        );
        let id = t.add("  Non olish ").unwrap();
        assert_eq!(t.get(id).unwrap().title, "Non olish");
    }

    #[test]
    fn toggle_counts_and_filters() {
        let mut t = Tasks::default();
        let a = t.add("a").unwrap();
        t.add("b").unwrap();
        assert!(t.toggle(a));
        assert!(!t.toggle(999));
        assert_eq!((t.active_count(), t.done_count()), (1, 1));
        assert_eq!(t.visible(Filter::Done).len(), 1);
        assert_eq!(t.visible(Filter::Active).len(), 1);
        assert_eq!(t.visible(Filter::All).len(), 2);
    }

    #[test]
    fn toggle_all_and_clear() {
        let mut t = Tasks::default();
        t.add("a").unwrap();
        t.add("b").unwrap();
        t.toggle_all();
        assert!(t.all_done());
        t.toggle_all();
        assert_eq!(t.active_count(), 2);
        t.toggle_all();
        assert_eq!(t.clear_done(), 2);
        assert!(t.is_empty() && !t.all_done());
    }

    #[test]
    fn rename_and_remove() {
        let mut t = Tasks::default();
        let a = t.add("a").unwrap();
        assert_eq!(t.rename(a, " "), Err(TitleError::Empty));
        t.rename(a, "yangi").unwrap();
        assert_eq!(t.get(a).unwrap().title, "yangi");
        assert!(t.remove(a));
        assert!(!t.remove(a));
    }

    #[test]
    fn take_and_restore_keep_position() {
        let mut t = Tasks::default();
        let a = t.add("a").unwrap();
        let b = t.add("b").unwrap();
        t.add("c").unwrap();
        let (index, task) = t.take(b).unwrap();
        assert_eq!(index, 1);
        t.restore(index, task.clone());
        t.restore(index, task); // takror — e'tiborsiz
        let titles: Vec<_> = t
            .visible(Filter::All)
            .into_iter()
            .map(|t| t.title)
            .collect();
        assert_eq!(titles, ["a", "b", "c"]);

        t.toggle(a);
        t.toggle(b);
        assert!((t.progress() - 2.0 / 3.0).abs() < 1e-6);
        let taken = t.take_done();
        assert_eq!(t.len(), 1);
        t.restore_all(taken);
        let titles: Vec<_> = t
            .visible(Filter::All)
            .into_iter()
            .map(|t| t.title)
            .collect();
        assert_eq!(titles, ["a", "b", "c"]);
        assert_eq!(Tasks::default().progress(), 0.0);
    }

    #[test]
    fn serialize_roundtrip_with_special_chars() {
        let mut t = Tasks::default();
        let a = t.add("tab\there \\ va \"qo'shtirnoq\"").unwrap();
        t.add("Ўзбекча ✓").unwrap();
        t.toggle(a);
        let restored = Tasks::parse(&t.serialize()).unwrap();
        assert_eq!(restored, t);
    }

    #[test]
    fn parse_is_robust() {
        assert!(Tasks::parse("").is_none());
        assert!(Tasks::parse("boshqa format").is_none());
        let data = "vazifa/1\n5\t1\tbir\nbuzuq qator\nx\t0\tid emas\n5\t0\ttakror\n7\t0\t   ";
        let mut t = Tasks::parse(data).unwrap();
        assert_eq!(t.len(), 1);
        assert!(t.get(5).unwrap().done);
        assert_eq!(t.add("keyingi").unwrap(), 6, "ID to'qnashmaydi");
    }
}
