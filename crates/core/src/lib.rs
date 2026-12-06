//! # vazifa-core
//!
//! Ilovaning butun biznes mantig'i shu yerda. Bu crate hech qanday UI,
//! fayl tizimi yoki tarmoqqa bog'liq emas — shuning uchun u **barcha**
//! platformalarda (Windows, macOS, Linux, Android, iOS, Web/WASM) bir xil
//! ishlaydi va oddiy `cargo test` bilan to'liq test qilinadi.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Vazifaning noyob identifikatori.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TaskId(pub u64);

/// Bitta vazifa.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    pub id: TaskId,
    pub title: String,
    pub done: bool,
}

/// Ro'yxatni ko'rsatish filtri.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Filter {
    #[default]
    All,
    Active,
    Completed,
}

impl Filter {
    pub const ALL: [Filter; 3] = [Filter::All, Filter::Active, Filter::Completed];

    pub fn label(self) -> &'static str {
        match self {
            Filter::All => "Hammasi",
            Filter::Active => "Faol",
            Filter::Completed => "Bajarilgan",
        }
    }

    pub fn matches(self, task: &Task) -> bool {
        match self {
            Filter::All => true,
            Filter::Active => !task.done,
            Filter::Completed => task.done,
        }
    }
}

/// Domen xatolari.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskError {
    EmptyTitle,
    TitleTooLong { max: usize },
    NotFound(TaskId),
}

impl fmt::Display for TaskError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TaskError::EmptyTitle => write!(f, "Vazifa nomi bo'sh bo'lishi mumkin emas"),
            TaskError::TitleTooLong { max } => {
                write!(f, "Vazifa nomi {max} belgidan oshmasligi kerak")
            }
            TaskError::NotFound(id) => write!(f, "Vazifa topilmadi: #{}", id.0),
        }
    }
}

impl std::error::Error for TaskError {}

/// Vazifalar ro'yxati — ilova holatining yagona manbai.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskList {
    tasks: Vec<Task>,
    next_id: u64,
}

impl TaskList {
    pub const MAX_TITLE_LEN: usize = 200;

    pub fn new() -> Self {
        Self::default()
    }

    fn validate_title(title: &str) -> Result<String, TaskError> {
        let title = title.trim();
        if title.is_empty() {
            return Err(TaskError::EmptyTitle);
        }
        if title.chars().count() > Self::MAX_TITLE_LEN {
            return Err(TaskError::TitleTooLong {
                max: Self::MAX_TITLE_LEN,
            });
        }
        Ok(title.to_owned())
    }

    pub fn add(&mut self, title: &str) -> Result<TaskId, TaskError> {
        let title = Self::validate_title(title)?;
        let id = TaskId(self.next_id);
        self.next_id += 1;
        self.tasks.push(Task {
            id,
            title,
            done: false,
        });
        Ok(id)
    }

    fn get_mut(&mut self, id: TaskId) -> Result<&mut Task, TaskError> {
        self.tasks
            .iter_mut()
            .find(|t| t.id == id)
            .ok_or(TaskError::NotFound(id))
    }

    pub fn get(&self, id: TaskId) -> Option<&Task> {
        self.tasks.iter().find(|t| t.id == id)
    }

    pub fn toggle(&mut self, id: TaskId) -> Result<bool, TaskError> {
        let task = self.get_mut(id)?;
        task.done = !task.done;
        Ok(task.done)
    }

    pub fn rename(&mut self, id: TaskId, title: &str) -> Result<(), TaskError> {
        let title = Self::validate_title(title)?;
        self.get_mut(id)?.title = title;
        Ok(())
    }

    pub fn remove(&mut self, id: TaskId) -> Result<Task, TaskError> {
        let pos = self
            .tasks
            .iter()
            .position(|t| t.id == id)
            .ok_or(TaskError::NotFound(id))?;
        Ok(self.tasks.remove(pos))
    }

    /// Bajarilganlarni o'chiradi va nechta o'chirilganini qaytaradi.
    pub fn clear_completed(&mut self) -> usize {
        let before = self.tasks.len();
        self.tasks.retain(|t| !t.done);
        before - self.tasks.len()
    }

    /// Hammasi bajarilgan bo'lsa — barchasini faol qiladi, aks holda barchasini bajarilgan.
    pub fn toggle_all(&mut self) {
        let target = !self.all_done();
        for t in &mut self.tasks {
            t.done = target;
        }
    }

    pub fn all_done(&self) -> bool {
        !self.tasks.is_empty() && self.tasks.iter().all(|t| t.done)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Task> {
        self.tasks.iter()
    }

    pub fn filtered(&self, filter: Filter) -> impl Iterator<Item = &Task> {
        self.tasks.iter().filter(move |t| filter.matches(t))
    }

    pub fn len(&self) -> usize {
        self.tasks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tasks.is_empty()
    }

    pub fn active_count(&self) -> usize {
        self.tasks.iter().filter(|t| !t.done).count()
    }

    pub fn completed_count(&self) -> usize {
        self.len() - self.active_count()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("TaskList har doim serializatsiya qilinadi")
    }

    /// JSONdan tiklaydi. Buzilgan ma'lumot bo'lsa — xato qaytaradi (panic emas).
    pub fn from_json(s: &str) -> Result<Self, serde_json::Error> {
        let mut list: TaskList = serde_json::from_str(s)?;
        // Buzilgan `next_id` bo'lsa ham ID to'qnashuvi bo'lmasligini kafolatlaymiz.
        let max_id = list.tasks.iter().map(|t| t.id.0 + 1).max().unwrap_or(0);
        list.next_id = list.next_id.max(max_id);
        Ok(list)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_trims_and_assigns_unique_ids() {
        let mut l = TaskList::new();
        let a = l.add("  Non olish  ").unwrap();
        let b = l.add("Kod yozish").unwrap();
        assert_ne!(a, b);
        assert_eq!(l.get(a).unwrap().title, "Non olish");
        assert_eq!(l.len(), 2);
    }

    #[test]
    fn rejects_empty_and_too_long_titles() {
        let mut l = TaskList::new();
        assert_eq!(l.add("   "), Err(TaskError::EmptyTitle));
        let long = "a".repeat(TaskList::MAX_TITLE_LEN + 1);
        assert!(matches!(l.add(&long), Err(TaskError::TitleTooLong { .. })));
        // Unicode: belgilar soni bo'yicha, baytlar bo'yicha emas
        let uz = "ў".repeat(TaskList::MAX_TITLE_LEN);
        assert!(l.add(&uz).is_ok());
    }

    #[test]
    fn toggle_filter_and_counts() {
        let mut l = TaskList::new();
        let a = l.add("a").unwrap();
        l.add("b").unwrap();
        assert!(l.toggle(a).unwrap());
        assert_eq!(l.active_count(), 1);
        assert_eq!(l.completed_count(), 1);
        assert_eq!(l.filtered(Filter::Completed).count(), 1);
        assert_eq!(l.filtered(Filter::Active).count(), 1);
        assert_eq!(l.filtered(Filter::All).count(), 2);
    }

    #[test]
    fn toggle_all_and_clear_completed() {
        let mut l = TaskList::new();
        l.add("a").unwrap();
        l.add("b").unwrap();
        l.toggle_all();
        assert!(l.all_done());
        l.toggle_all();
        assert_eq!(l.active_count(), 2);
        l.toggle_all();
        assert_eq!(l.clear_completed(), 2);
        assert!(l.is_empty());
        assert!(!l.all_done());
    }

    #[test]
    fn missing_ids_are_errors_not_panics() {
        let mut l = TaskList::new();
        let ghost = TaskId(42);
        assert_eq!(l.toggle(ghost), Err(TaskError::NotFound(ghost)));
        assert_eq!(l.remove(ghost), Err(TaskError::NotFound(ghost)));
        assert_eq!(l.rename(ghost, "x"), Err(TaskError::NotFound(ghost)));
    }

    #[test]
    fn json_roundtrip_and_id_repair() {
        let mut l = TaskList::new();
        let a = l.add("a").unwrap();
        l.toggle(a).unwrap();
        let restored = TaskList::from_json(&l.to_json()).unwrap();
        assert_eq!(restored, l);

        // next_id buzilgan bo'lsa ham yangi ID takrorlanmaydi
        let broken = r#"{"tasks":[{"id":5,"title":"x","done":false}],"next_id":0}"#;
        let mut r = TaskList::from_json(broken).unwrap();
        assert_eq!(r.add("y").unwrap(), TaskId(6));

        assert!(TaskList::from_json("not json").is_err());
    }
}
