//! Ilova mantig'i: UI'siz, platformasiz, to'liq test qilingan.

use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
    pub id: u64,
    pub title: String,
    pub done: bool,
    pub priority: Priority,
    /// Muddat: `"YYYY-MM-DD"` yoki bo'sh.
    pub due: String,
    /// Kichik qadamlar (checklist).
    pub steps: Vec<Step>,
    pub repeat: Repeat,
    /// Bajarilgan sana (`"YYYY-MM-DD"`); bajarilmagan bo'lsa — bo'sh.
    pub done_on: String,
    /// Izoh: erkin, ko'p qatorli matn.
    pub notes: String,
}

/// Vazifa ichidagi bitta qadam. `id` faqat shu vazifa ichida yagona.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub id: u32,
    pub title: String,
    pub done: bool,
}

impl Task {
    /// (bajarilgan, jami) qadamlar.
    pub fn step_progress(&self) -> (usize, usize) {
        let done = self.steps.iter().filter(|s| s.done).count();
        (done, self.steps.len())
    }

    fn push_step(&mut self, title: String, done: bool) -> u32 {
        let id = self.steps.iter().map(|s| s.id + 1).max().unwrap_or(0);
        self.steps.push(Step { id, title, done });
        id
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    Low,
    #[default]
    Normal,
    High,
}

impl Priority {
    pub const OPTIONS: [(Priority, &'static str); 3] = [
        (Priority::High, "Yuqori"),
        (Priority::Normal, "Oddiy"),
        (Priority::Low, "Past"),
    ];

    fn code(self) -> char {
        match self {
            Priority::Low => 'l',
            Priority::Normal => 'n',
            Priority::High => 'h',
        }
    }

    fn from_code(code: &str) -> Priority {
        match code {
            "l" => Priority::Low,
            "h" => Priority::High,
            _ => Priority::Normal,
        }
    }
}

/// Muddatning bugunga nisbatan holati.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Due {
    None,
    Overdue(i64),
    Today,
    Tomorrow,
    Later(i64),
}

impl Due {
    /// `due` va `today` — `"YYYY-MM-DD"`. Noto'g'ri sana — `Due::None`.
    pub fn of(due: &str, today: &str) -> Due {
        let (Some(due), Some(today)) = (day_number(due), day_number(today)) else {
            return Due::None;
        };
        match due - today {
            d if d < 0 => Due::Overdue(-d),
            0 => Due::Today,
            1 => Due::Tomorrow,
            d => Due::Later(d),
        }
    }
}

/// `"2026-12-07"` → `"7-dekabr"`.
pub fn format_date(date: &str) -> Option<String> {
    const MONTHS: [&str; 12] = [
        "yanvar", "fevral", "mart", "aprel", "may", "iyun", "iyul", "avgust", "sentabr", "oktabr",
        "noyabr", "dekabr",
    ];
    let (_, m, d) = parse_date(date)?;
    Some(format!("{d}-{}", MONTHS[m as usize - 1]))
}

fn parse_date(date: &str) -> Option<(i64, u32, u32)> {
    let mut parts = date.splitn(3, '-');
    let y = parts.next()?.parse::<i64>().ok()?;
    let m = parts.next()?.parse::<u32>().ok()?;
    let d = parts.next()?.parse::<u32>().ok()?;
    (1..=days_in_month(y, m)?).contains(&d).then_some((y, m, d))
}

fn days_in_month(y: i64, m: u32) -> Option<u32> {
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    Some(match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    })
}

fn format_ymd(y: i64, m: u32, d: u32) -> String {
    format!("{y:04}-{m:02}-{d:02}")
}

/// 1970-01-01 dan beri kunlar → sana (`day_number`ga teskari).
fn date_of(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    format_ymd(y, m, d)
}

/// Takrorlanish.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Repeat {
    #[default]
    Never,
    Daily,
    Weekly,
    Monthly,
}

impl Repeat {
    pub const OPTIONS: [(Repeat, &'static str); 4] = [
        (Repeat::Never, "Takrorlanmaydi"),
        (Repeat::Daily, "Har kuni"),
        (Repeat::Weekly, "Har hafta"),
        (Repeat::Monthly, "Har oy"),
    ];

    pub fn label(self) -> &'static str {
        Repeat::OPTIONS[self as usize].1
    }

    fn code(self) -> char {
        match self {
            Repeat::Never => '-',
            Repeat::Daily => 'd',
            Repeat::Weekly => 'w',
            Repeat::Monthly => 'm',
        }
    }

    fn from_code(code: &str) -> Repeat {
        match code {
            "d" => Repeat::Daily,
            "w" => Repeat::Weekly,
            "m" => Repeat::Monthly,
            _ => Repeat::Never,
        }
    }

    /// Keyingi sana. Oylik: 31-yanvar → 28/29-fevral (oy oxiriga qisiladi).
    pub fn next(self, date: &str) -> Option<String> {
        let (y, m, d) = parse_date(date)?;
        match self {
            Repeat::Never => None,
            Repeat::Daily => Some(date_of(day_number(date)? + 1)),
            Repeat::Weekly => Some(date_of(day_number(date)? + 7)),
            Repeat::Monthly => {
                let (y, m) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
                Some(format_ymd(y, m, d.min(days_in_month(y, m)?)))
            }
        }
    }
}

/// Vazifani "bajarildi" deb belgilash natijasi.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Completion {
    Done,
    Undone,
    /// Takrorlanadigan vazifa: bajarilgan deb hisoblandi va keyingi muddatga o'tdi.
    Rescheduled(String),
    NotFound,
}

/// Sana → 1970-01-01 dan beri kunlar (Howard Hinnant algoritmi).
fn day_number(date: &str) -> Option<i64> {
    let (y, m, d) = parse_date(date)?;
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (i64::from(m) + 9) % 12;
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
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

/// Ro'yxat tartibi.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sort {
    /// Qo'shilgan tartibda.
    #[default]
    Added,
    /// Muddati yaqinlari oldin, muddatsizlar oxirida.
    Due,
    /// Muhimlari oldin.
    Priority,
}

impl Sort {
    pub const OPTIONS: [(Sort, &'static str); 3] = [
        (Sort::Added, "Qo'shilgan tartibda"),
        (Sort::Due, "Muddat bo'yicha"),
        (Sort::Priority, "Muhimlik bo'yicha"),
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Sort::Added => "added",
            Sort::Due => "due",
            Sort::Priority => "priority",
        }
    }

    pub fn parse(s: &str) -> Option<Sort> {
        Sort::OPTIONS
            .iter()
            .map(|(sort, _)| *sort)
            .find(|sort| sort.as_str() == s)
    }

    /// Barqaror saralash: teng elementlar qo'shilgan tartibini saqlaydi.
    pub fn apply(self, tasks: &mut [Task]) {
        match self {
            Sort::Added => {}
            // "YYYY-MM-DD" satrlari sana tartibida solishtiriladi; muddatsizlar oxirida.
            Sort::Due => insertion_sort(tasks, &|a, b| {
                !a.due.is_empty() && (b.due.is_empty() || a.due < b.due)
            }),
            Sort::Priority => insertion_sort(tasks, &|a, b| a.priority > b.priority),
        }
    }
}

/// Qo'yib saralash: barqaror va juda ixcham. Standart `sort_by` har bir
/// solishtirish uchun wasm'ga bir necha KB kod qo'shadi, vazifalar esa yuzlab, xolos.
fn insertion_sort(items: &mut [Task], before: &dyn Fn(&Task, &Task) -> bool) {
    for i in 1..items.len() {
        let mut j = i;
        while j > 0 && before(&items[j], &items[j - 1]) {
            items.swap(j, j - 1);
            j -= 1;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitleError {
    Empty,
    TooLong,
    TooManySteps,
}

impl fmt::Display for TitleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TitleError::Empty => write!(f, "Vazifa nomini yozing"),
            TitleError::TooLong => write!(f, "Nom {} belgidan oshmasin", Tasks::MAX_TITLE),
            TitleError::TooManySteps => write!(f, "Ko'pi bilan {} ta qadam", Tasks::MAX_STEPS),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tasks {
    items: Vec<Task>,
    next_id: u64,
    /// Kunlik bajarilganlar soni: `(sana, son)`, sana bo'yicha tartiblangan.
    /// Takrorlanadigan vazifalar har bajarilganda ham hisoblanadi.
    history: Vec<(String, u32)>,
}

/// Haftaning qisqa kun nomlari (dushanbadan).
pub const WEEKDAYS: [&str; 7] = ["Du", "Se", "Ch", "Pa", "Ju", "Sh", "Ya"];

/// Haftaning kuni: 0 — dushanba ... 6 — yakshanba.
pub fn weekday(date: &str) -> Option<usize> {
    // 1970-01-01 — payshanba (3).
    day_number(date).map(|d| (d + 3).rem_euclid(7) as usize)
}

impl Tasks {
    pub const MAX_TITLE: usize = 200;
    const FORMAT: &'static str = "vazifa/5";
    const FORMAT_V4: &'static str = "vazifa/4";
    const FORMAT_V3: &'static str = "vazifa/3";
    const FORMAT_V2: &'static str = "vazifa/2";
    const FORMAT_V1: &'static str = "vazifa/1";
    pub const MAX_STEPS: usize = 50;
    /// Izoh uzunligi chegarasi (belgilar).
    pub const MAX_NOTES: usize = 5000;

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
            priority: Priority::Normal,
            due: String::new(),
            steps: Vec::new(),
            repeat: Repeat::Never,
            done_on: String::new(),
            notes: String::new(),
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

    /// Foydalanuvchi vazifani belgiladi/belgini olib tashladi. Takrorlanadigan
    /// vazifa bajarilganda belgilanmaydi — muddati keyingi sanaga suriladi
    /// (bugundan keyingi birinchi sana) va qadamlari qayta ochiladi.
    pub fn complete(&mut self, id: u64, today: &str) -> Completion {
        let Some(task) = self.find_mut(id) else {
            return Completion::NotFound;
        };
        if task.done {
            task.done = false;
            let day = std::mem::take(&mut task.done_on);
            self.record(&day, false);
            return Completion::Undone;
        }
        let base = if parse_date(&task.due).is_some() {
            task.due.as_str()
        } else {
            today
        };
        let Some(mut next) = task.repeat.next(base) else {
            task.done = true;
            task.done_on = today.to_owned();
            self.record(today, true);
            return Completion::Done;
        };
        // Kechikkan vazifa: o'tib ketgan sanalarni sakrab o'tamiz.
        while next.as_str() <= today {
            match task.repeat.next(&next) {
                Some(n) => next = n,
                None => break,
            }
        }
        task.due = next.clone();
        for step in &mut task.steps {
            step.done = false;
        }
        self.record(today, true);
        Completion::Rescheduled(next)
    }

    /// Kunlik hisobni bittaga oshiradi/kamaytiradi. 120 kundan eskilari tashlanadi.
    pub fn record(&mut self, day: &str, add: bool) {
        if parse_date(day).is_none() {
            return;
        }
        let at = self.history.partition_point(|(d, _)| d.as_str() < day);
        match self.history.get_mut(at) {
            Some((d, n)) if d == day => {
                *n = if add { *n + 1 } else { n.saturating_sub(1) };
                if *n == 0 {
                    self.history.remove(at);
                }
            }
            _ if add => self.history.insert(at, (day.to_owned(), 1)),
            _ => {}
        }
        let excess = self.history.len().saturating_sub(120);
        self.history.drain(..excess);
    }

    /// `today` bilan tugaydigan `days` kunlik hisob: `(sana, son)`, eskisidan.
    pub fn completed_last(&self, today: &str, days: usize) -> Vec<(String, u32)> {
        let Some(end) = day_number(today) else {
            return Vec::new();
        };
        (0..days as i64)
            .rev()
            .map(|back| {
                let day = date_of(end - back);
                let count = self
                    .history
                    .iter()
                    .find(|(d, _)| *d == day)
                    .map_or(0, |(_, n)| *n);
                (day, count)
            })
            .collect()
    }

    /// Vazifani avvalgi holatiga qaytaradi ("Qaytarish" uchun). Topilmasa — hech narsa.
    pub fn replace(&mut self, task: Task) {
        if let Some(t) = self.find_mut(task.id) {
            *t = task;
        }
    }

    pub fn set_repeat(&mut self, id: u64, repeat: Repeat) {
        if let Some(t) = self.find_mut(id) {
            t.repeat = repeat;
        }
    }

    /// Vazifani `from` o'rindan `to` o'ringa ko'chiradi (qo'shilgan tartibda).
    pub fn move_task(&mut self, from: usize, to: usize) {
        if from < self.items.len() && to < self.items.len() {
            let task = self.items.remove(from);
            self.items.insert(to, task);
        }
    }

    /// Qadamni `from` o'rindan `to` o'ringa ko'chiradi.
    pub fn move_step(&mut self, id: u64, from: usize, to: usize) {
        if let Some(t) = self.find_mut(id)
            && from < t.steps.len()
            && to < t.steps.len()
        {
            let step = t.steps.remove(from);
            t.steps.insert(to, step);
        }
    }

    pub fn rename(&mut self, id: u64, title: &str) -> Result<(), TitleError> {
        let title = Self::validate(title)?.to_owned();
        if let Some(t) = self.find_mut(id) {
            t.title = title;
        }
        Ok(())
    }

    /// Vazifaga qadam qo'shadi; qadam ID'sini qaytaradi.
    pub fn add_step(&mut self, id: u64, title: &str) -> Result<u32, TitleError> {
        let title = Self::validate(title)?.to_owned();
        let task = self.find_mut(id).ok_or(TitleError::Empty)?;
        if task.steps.len() >= Self::MAX_STEPS {
            return Err(TitleError::TooManySteps);
        }
        Ok(task.push_step(title, false))
    }

    pub fn toggle_step(&mut self, id: u64, step: u32) {
        if let Some(s) = self.step_mut(id, step) {
            s.done = !s.done;
        }
    }

    pub fn remove_step(&mut self, id: u64, step: u32) {
        if let Some(t) = self.find_mut(id) {
            t.steps.retain(|s| s.id != step);
        }
    }

    fn step_mut(&mut self, id: u64, step: u32) -> Option<&mut Step> {
        self.find_mut(id)?.steps.iter_mut().find(|s| s.id == step)
    }

    pub fn set_priority(&mut self, id: u64, priority: Priority) {
        if let Some(t) = self.find_mut(id) {
            t.priority = priority;
        }
    }

    /// Izohni o'rnatadi (chetlaridagi bo'shliqlar olib tashlanadi, uzunligi cheklanadi).
    pub fn set_notes(&mut self, id: u64, notes: &str) {
        let notes: String = notes.trim().chars().take(Self::MAX_NOTES).collect();
        if let Some(t) = self.find_mut(id) {
            t.notes = notes;
        }
    }

    /// Muddatni o'rnatadi; noto'g'ri sana — muddat olib tashlanadi.
    pub fn set_due(&mut self, id: u64, due: &str) {
        let due = if parse_date(due).is_some() { due } else { "" };
        if let Some(t) = self.find_mut(id) {
            t.due = due.to_owned();
        }
    }

    /// Faol vazifalardan muddati o'tganlari soni.
    pub fn overdue_count(&self, today: &str) -> usize {
        self.items
            .iter()
            .filter(|t| !t.done && matches!(Due::of(&t.due, today), Due::Overdue(_)))
            .count()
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
    /// Hammasini bajarilgan (yoki hammasi bajarilgan bo'lsa — faol) qiladi.
    /// Tarix ham yangilanadi; takrorlanadigan vazifalar bu yerda surilmaydi.
    pub fn toggle_all(&mut self, today: &str) {
        let target = !self.all_done();
        let mut changes = Vec::new();
        for t in &mut self.items {
            if t.done == target {
                continue;
            }
            t.done = target;
            if target {
                t.done_on = today.to_owned();
                changes.push(today.to_owned());
            } else {
                changes.push(std::mem::take(&mut t.done_on));
            }
        }
        for day in changes {
            self.record(&day, target);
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

    /// Boshqa ro'yxatdagi vazifalarni yangi ID bilan qo'shadi. Nomi, holati, muhimligi
    /// va muddati bir xil vazifa allaqachon bo'lsa — o'tkazib yuboriladi.
    /// Qo'shilganlar sonini qaytaradi.
    pub fn merge(&mut self, other: Tasks) -> usize {
        let mut added = 0;
        for mut task in other.items {
            let duplicate = self.items.iter().any(|t| {
                t.title == task.title
                    && t.done == task.done
                    && t.priority == task.priority
                    && t.due == task.due
                    && t.repeat == task.repeat
            });
            if duplicate {
                continue;
            }
            task.id = self.next_id;
            self.next_id += 1;
            self.items.push(task);
            added += 1;
        }
        added
    }

    /// Filtr, qidiruv so'zi (katta-kichik harf farqsiz) va tartib bo'yicha ro'yxat.
    pub fn query(&self, filter: Filter, search: &str, sort: Sort) -> Vec<Task> {
        let needle = search.trim();
        let mut out: Vec<Task> = self
            .items
            .iter()
            .filter(|t| filter.matches(t) && contains_folded(&t.title, needle))
            .cloned()
            .collect();
        sort.apply(&mut out);
        out
    }

    /// Qidiruvga mos keladigan, filtr bo'yicha vazifalar soni.
    pub fn count(&self, filter: Filter, search: &str) -> usize {
        let needle = search.trim();
        self.items
            .iter()
            .filter(|t| filter.matches(t) && contains_folded(&t.title, needle))
            .count()
    }

    /// Oddiy matnli format: `id<TAB>0|1<TAB>l|n|h<TAB>-|d|w|m<TAB>muddat<TAB>nom`, undan keyin
    /// shu vazifaning qadamlari: `-<TAB>0|1<TAB>nom` va izohi: `#<TAB>matn`. Maxsus belgilar ekranlanadi.
    /// Eski formatlar ham o'qiladi: `vazifa/1` (`id<TAB>0|1<TAB>nom`), `vazifa/2`
    /// (qadamsiz, takrorlanishsiz) va `vazifa/3` (takrorlanishsiz).
    pub fn serialize(&self) -> String {
        let mut out = String::from(Self::FORMAT);
        for t in &self.items {
            out.push('\n');
            out.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}",
                t.id,
                u8::from(t.done),
                t.done_on,
                t.priority.code(),
                t.repeat.code(),
                t.due,
                escape(&t.title)
            ));
            for step in &t.steps {
                out.push_str(&format!(
                    "\n-\t{}\t{}",
                    u8::from(step.done),
                    escape(&step.title)
                ));
            }
            if !t.notes.is_empty() {
                out.push_str(&format!("\n#\t{}", escape(&t.notes)));
            }
        }
        for (day, count) in &self.history {
            out.push_str(&format!("\n@\t{day}\t{count}"));
        }
        out
    }

    /// Buzilgan qatorlar tashlab yuboriladi; format umuman tanilmasa — `None`.
    pub fn parse(data: &str) -> Option<Tasks> {
        let mut lines = data.lines();
        // Vazifa qatoridagi ustunlar soni.
        let columns = match lines.next()? {
            Self::FORMAT => 7,
            Self::FORMAT_V4 => 6,
            Self::FORMAT_V3 | Self::FORMAT_V2 => 5,
            Self::FORMAT_V1 => 3,
            _ => return None,
        };
        let mut tasks = Tasks::default();
        // Qadam qatorlari faqat to'g'ri o'qilgan vazifaga tegishli.
        let mut owner_ok = false;
        for line in lines {
            if let Some(entry) = line.strip_prefix("@\t") {
                if let Some((day, count)) = entry.split_once('\t')
                    && let Ok(count) = count.parse::<u32>()
                {
                    for _ in 0..count.min(1000) {
                        tasks.record(day, true);
                    }
                }
                continue;
            }
            if let Some(notes) = line.strip_prefix("#\t") {
                if let Some(task) = tasks.items.last_mut().filter(|_| owner_ok) {
                    task.notes = unescape(notes).chars().take(Self::MAX_NOTES).collect();
                }
                continue;
            }
            if let Some(step) = line.strip_prefix("-\t") {
                let Some((done, title)) = step.split_once('\t') else {
                    continue;
                };
                let title = unescape(title);
                let task = tasks.items.last_mut().filter(|_| owner_ok);
                if let (Some(task), Ok(title)) = (task, Self::validate(&title))
                    && task.steps.len() < Self::MAX_STEPS
                {
                    task.push_step(title.to_owned(), done == "1");
                }
                continue;
            }
            owner_ok = false;
            let mut parts = line.splitn(columns, '\t');
            let (Some(id), Some(done)) = (parts.next(), parts.next()) else {
                continue;
            };
            let done_on = match columns {
                7 => parts
                    .next()
                    .filter(|d| parse_date(d).is_some())
                    .unwrap_or(""),
                _ => "",
            };
            let priority = match columns {
                3 => Priority::Normal,
                _ => Priority::from_code(parts.next().unwrap_or("")),
            };
            let repeat = match columns {
                6 | 7 => Repeat::from_code(parts.next().unwrap_or("")),
                _ => Repeat::Never,
            };
            let due = match columns {
                3 => "",
                _ => parts
                    .next()
                    .filter(|d| parse_date(d).is_some())
                    .unwrap_or(""),
            };
            let Some(title) = parts.next() else {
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
                priority,
                due: due.to_owned(),
                steps: Vec::new(),
                repeat,
                done_on: if done == "1" {
                    done_on.to_owned()
                } else {
                    String::new()
                },
                notes: String::new(),
            });
            owner_ok = true;
            tasks.next_id = tasks.next_id.max(id + 1);
        }
        Some(tasks)
    }
}

/// Katta-kichik harf farqsiz qidiruv: lotin (Latin-1 bilan) va kirill (o'zbekcha
/// Ў Қ Ғ Ҳ ham) harflari. `str::to_lowercase` butun Unicode jadvalini wasm'ga
/// qo'shadi (~15 KB), vazifa nomlari uchun esa shu harflar yetarli.
fn contains_folded(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    let mut start = haystack.chars();
    loop {
        let mut hay = start.clone();
        if needle
            .chars()
            .all(|n| hay.next().map(fold) == Some(fold(n)))
        {
            return true;
        }
        if start.next().is_none() {
            return false;
        }
    }
}

fn fold(c: char) -> char {
    let code = c as u32;
    let lower = match code {
        0x41..=0x5A | 0xC0..=0xD6 | 0xD8..=0xDE | 0x410..=0x42F => code + 0x20,
        0x400..=0x40F => code + 0x50,
        // Kengaytirilgan kirill: juft — katta, toq — kichik (Қ Ғ Ҳ Ң Ү Ө ...).
        0x460..=0x4BF | 0x4D0..=0x52F if code.is_multiple_of(2) => code + 1,
        0x4C1..=0x4CE if !code.is_multiple_of(2) => code + 1,
        _ => code,
    };
    char::from_u32(lower).unwrap_or(c)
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
        t.toggle_all("2026-12-07");
        assert!(t.all_done());
        t.toggle_all("2026-12-07");
        assert_eq!(t.active_count(), 2);
        t.toggle_all("2026-12-07");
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
        t.set_priority(a, Priority::High);
        t.set_due(a, "2026-12-07");
        let restored = Tasks::parse(&t.serialize()).unwrap();
        assert_eq!(restored, t);
    }

    #[test]
    fn sorting_is_stable() {
        let mut t = Tasks::default();
        for (title, priority, due) in [
            ("a", Priority::Normal, ""),
            ("b", Priority::High, "2026-03-01"),
            ("c", Priority::Low, "2026-01-10"),
            ("d", Priority::High, ""),
            ("e", Priority::Normal, "2026-01-10"),
        ] {
            let id = t.add(title).unwrap();
            t.set_priority(id, priority);
            t.set_due(id, due);
        }
        let titles = |sort| {
            t.query(Filter::All, "", sort)
                .into_iter()
                .map(|t| t.title)
                .collect::<Vec<_>>()
        };
        assert_eq!(titles(Sort::Added), ["a", "b", "c", "d", "e"]);
        assert_eq!(titles(Sort::Due), ["c", "e", "b", "a", "d"]);
        assert_eq!(titles(Sort::Priority), ["b", "d", "a", "e", "c"]);
        for (sort, _) in Sort::OPTIONS {
            assert_eq!(Sort::parse(sort.as_str()), Some(sort));
        }
    }

    #[test]
    fn search_ignores_case_and_spaces() {
        let mut t = Tasks::default();
        t.add("Non olish").unwrap();
        let b = t.add("NONVOYXONAGA borish").unwrap();
        t.add("Ўзбекча Матн").unwrap();
        t.toggle(b);
        let found = |q: &str, f| {
            t.query(f, q, Sort::Added)
                .into_iter()
                .map(|t| t.title)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            found("  non ", Filter::All),
            ["Non olish", "NONVOYXONAGA borish"]
        );
        assert_eq!(found("non", Filter::Done), ["NONVOYXONAGA borish"]);
        assert_eq!(found("матн", Filter::All), ["Ўзбекча Матн"]);
        assert_eq!(found("", Filter::All).len(), 3);
        assert_eq!(t.count(Filter::Active, "NON"), 1);
        assert!(found("yo'q", Filter::All).is_empty());
        assert_eq!(found("ЎЗБЕК", Filter::All), ["Ўзбекча Матн"]);
        assert!(contains_folded("ҚОҒОЗ ҲАМ", "қоғоз ҳам"));
        assert!(contains_folded("ÉTÉ Ä", "été ä"));
        assert!(contains_folded("aab", "ab"), "qayta boshlash to'g'ri");
        assert!(!contains_folded("ab", "abc"));
    }

    #[test]
    fn merge_skips_duplicates_and_renumbers() {
        let mut a = Tasks::default();
        a.add("bir").unwrap();
        let mut b = Tasks::default();
        b.add("bir").unwrap();
        let two = b.add("ikki").unwrap();
        b.set_priority(two, Priority::High);
        assert_eq!(a.merge(b.clone()), 1);
        assert_eq!(a.len(), 2);
        let ikki = a.query(Filter::All, "ikki", Sort::Added).remove(0);
        assert_eq!((ikki.id, ikki.priority), (1, Priority::High));
        assert_eq!(a.merge(b), 0, "takroriy import hech narsa qo'shmaydi");
    }

    #[test]
    fn steps_roundtrip_and_ownership() {
        let mut t = Tasks::default();
        let a = t.add("Sayohat").unwrap();
        let s1 = t.add_step(a, "Chipta olish").unwrap();
        let s2 = t.add_step(a, "Sumka\tyig'ish").unwrap();
        assert_eq!(t.add_step(a, "  "), Err(TitleError::Empty));
        t.toggle_step(a, s1);
        assert_eq!(t.get(a).unwrap().step_progress(), (1, 2));
        let restored = Tasks::parse(&t.serialize()).unwrap();
        assert_eq!(restored, t);

        t.remove_step(a, s1);
        assert_eq!(t.get(a).unwrap().steps[0].id, s2);
        assert_eq!(t.add_step(a, "yangi").unwrap(), s2 + 1, "ID takrorlanmaydi");

        // Buzuq vazifadan keyingi qadamlar boshqa vazifaga yopishmaydi.
        let data = "vazifa/3\n0\t0\tn\t\tbir\n-\t1\tqadam\nx\t0\tn\t\tbuzuq\n-\t0\tbegona";
        assert_eq!(
            Tasks::parse(data).unwrap().get(0).unwrap().repeat,
            Repeat::Never
        );
        let t = Tasks::parse(data).unwrap();
        let steps: Vec<_> = t.get(0).unwrap().steps.iter().map(|s| &s.title).collect();
        assert_eq!(steps, ["qadam"]);

        let mut many = Tasks::default();
        let id = many.add("ko'p").unwrap();
        for i in 0..Tasks::MAX_STEPS {
            many.add_step(id, &format!("q{i}")).unwrap();
        }
        assert_eq!(many.add_step(id, "ortiqcha"), Err(TitleError::TooManySteps));
    }

    #[test]
    fn notes_roundtrip() {
        let mut t = Tasks::default();
        let a = t.add("Sayohat").unwrap();
        t.add_step(a, "Chipta").unwrap();
        t.set_notes(a, "  Pasport\n\tviza — 3 kun\\ \n");
        assert_eq!(t.get(a).unwrap().notes, "Pasport\n\tviza — 3 kun\\");
        let b = t.add("Bo'sh").unwrap();
        let data = t.serialize();
        assert_eq!(data.lines().filter(|l| l.starts_with("#\t")).count(), 1);
        let restored = Tasks::parse(&data).unwrap();
        assert_eq!(restored, t);
        assert!(restored.get(b).unwrap().notes.is_empty());
        // Buzuq vazifadan keyingi izoh boshqasiga yopishmaydi.
        let bad = "vazifa/5\n0\t0\t\tn\t-\t\tbir\nx\t0\t\tn\t-\t\tbuzuq\n#\tbegona";
        assert!(Tasks::parse(bad).unwrap().get(0).unwrap().notes.is_empty());
        t.set_notes(a, &"x".repeat(Tasks::MAX_NOTES + 10));
        assert_eq!(t.get(a).unwrap().notes.chars().count(), Tasks::MAX_NOTES);
    }

    #[test]
    fn repeat_dates() {
        assert_eq!(
            Repeat::Daily.next("2026-12-31").as_deref(),
            Some("2027-01-01")
        );
        assert_eq!(
            Repeat::Weekly.next("2026-02-25").as_deref(),
            Some("2026-03-04")
        );
        assert_eq!(
            Repeat::Monthly.next("2026-01-31").as_deref(),
            Some("2026-02-28")
        );
        assert_eq!(
            Repeat::Monthly.next("2028-01-31").as_deref(),
            Some("2028-02-29")
        );
        assert_eq!(
            Repeat::Monthly.next("2026-12-15").as_deref(),
            Some("2027-01-15")
        );
        assert_eq!(Repeat::Never.next("2026-12-15"), None);
        assert_eq!(Repeat::Daily.next("bugun"), None);
        for days in [-1000, 0, 59, 365, 20_000] {
            assert_eq!(day_number(&date_of(days)), Some(days));
        }
    }

    #[test]
    fn completing_recurring_task_reschedules() {
        let today = "2026-12-07";
        let mut t = Tasks::default();
        let a = t.add("Gullarga suv quyish").unwrap();
        t.set_repeat(a, Repeat::Daily);
        t.add_step(a, "Xona gullari").unwrap();
        t.toggle_step(a, 0);

        // Muddatsiz: bugundan boshlab hisoblanadi.
        assert_eq!(
            t.complete(a, today),
            Completion::Rescheduled("2026-12-08".into())
        );
        let task = t.get(a).unwrap();
        assert!(!task.done && !task.steps[0].done, "qayta ochiladi");

        // Kechikkan: o'tgan sanalar sakrab o'tiladi.
        t.set_due(a, "2026-12-01");
        assert_eq!(
            t.complete(a, today),
            Completion::Rescheduled("2026-12-08".into())
        );
        t.set_repeat(a, Repeat::Weekly);
        t.set_due(a, "2026-12-07");
        assert_eq!(
            t.complete(a, today),
            Completion::Rescheduled("2026-12-14".into())
        );

        // Oddiy vazifa — odatdagidek.
        let b = t.add("oddiy").unwrap();
        assert_eq!(t.complete(b, today), Completion::Done);
        assert_eq!(t.complete(b, today), Completion::Undone);
        assert_eq!(t.complete(99, today), Completion::NotFound);

        let restored = Tasks::parse(&t.serialize()).unwrap();
        assert_eq!(restored, t);
    }

    #[test]
    fn move_step_keeps_bounds() {
        let mut t = Tasks::default();
        let a = t.add("a").unwrap();
        for s in ["1", "2", "3"] {
            t.add_step(a, s).unwrap();
        }
        t.move_step(a, 0, 2);
        t.move_step(a, 5, 0);
        let order: Vec<_> = t
            .get(a)
            .unwrap()
            .steps
            .iter()
            .map(|s| s.title.as_str())
            .collect();
        assert_eq!(order, ["2", "3", "1"]);

        let b = t.add("b").unwrap();
        t.move_task(1, 0);
        t.move_task(0, 9);
        assert_eq!(t.query(Filter::All, "", Sort::Added)[0].id, b);
    }

    #[test]
    fn history_counts_completions() {
        let mut t = Tasks::default();
        let a = t.add("a").unwrap();
        let b = t.add("b").unwrap();
        let sport = t.add("sport").unwrap();
        t.set_repeat(sport, Repeat::Daily);

        assert_eq!(t.complete(a, "2026-12-06"), Completion::Done);
        t.complete(b, "2026-12-07");
        t.complete(sport, "2026-12-07");
        t.complete(sport, "2026-12-07");
        let last = t.completed_last("2026-12-07", 3);
        assert_eq!(
            last,
            [
                ("2026-12-05".to_owned(), 0),
                ("2026-12-06".to_owned(), 1),
                ("2026-12-07".to_owned(), 3)
            ]
        );
        // Belgini olib tashlash — o'sha kun kamayadi.
        assert_eq!(t.complete(a, "2026-12-07"), Completion::Undone);
        assert_eq!(t.completed_last("2026-12-07", 2)[0].1, 0);

        let restored = Tasks::parse(&t.serialize()).unwrap();
        assert_eq!(restored, t);
        assert_eq!(weekday("2026-12-07"), Some(0), "dushanba");
        assert_eq!(weekday("2026-12-13"), Some(6), "yakshanba");

        // toggle_all tarixni ham yangilaydi.
        t.toggle_all("2026-12-08");
        assert_eq!(t.completed_last("2026-12-08", 1)[0].1, 2);
        t.toggle_all("2026-12-08");
        assert_eq!(t.completed_last("2026-12-08", 1)[0].1, 0);

        let mut long = Tasks::default();
        for d in 0..200 {
            long.record(&date_of(20_000 + d), true);
        }
        assert_eq!(long.history.len(), 120);
    }

    #[test]
    fn reads_old_format() {
        let t = Tasks::parse("vazifa/1\n3\t1\teski\tvazifa").unwrap();
        let task = t.get(3).unwrap();
        assert_eq!(task.title, "eski\tvazifa");
        assert_eq!((task.priority, task.due.as_str()), (Priority::Normal, ""));
    }

    #[test]
    fn due_dates() {
        let today = "2026-12-31";
        assert_eq!(Due::of("", today), Due::None);
        assert_eq!(Due::of("2026-13-01", today), Due::None);
        assert_eq!(Due::of("2026-12-30", today), Due::Overdue(1));
        assert_eq!(Due::of("2026-12-31", today), Due::Today);
        assert_eq!(Due::of("2027-01-01", today), Due::Tomorrow);
        assert_eq!(Due::of("2027-03-01", today), Due::Later(60));
        assert_eq!(
            Due::of("2024-03-01", "2024-02-28"),
            Due::Later(2),
            "kabisa yili"
        );
        assert_eq!(format_date("2026-12-07").as_deref(), Some("7-dekabr"));
        assert_eq!(format_date("bugun"), None);

        let mut t = Tasks::default();
        let a = t.add("a").unwrap();
        let b = t.add("b").unwrap();
        t.set_due(a, "2026-01-01");
        t.set_due(b, "noto'g'ri");
        assert_eq!(t.get(b).unwrap().due, "");
        assert_eq!(t.overdue_count(today), 1);
        t.toggle(a);
        assert_eq!(t.overdue_count(today), 0, "bajarilgani hisoblanmaydi");
    }

    #[test]
    fn parse_is_robust() {
        assert!(Tasks::parse("").is_none());
        assert!(Tasks::parse("boshqa format").is_none());
        let data = "vazifa/2\n5\t1\th\t2026-02-30\tbir\nbuzuq qator\nx\t0\tn\t\tid emas\n5\t0\tn\t\ttakror\n7\t0\tn\t\t   ";
        let mut t = Tasks::parse(data).unwrap();
        assert_eq!(t.len(), 1);
        assert!(t.get(5).unwrap().done);
        assert_eq!(t.get(5).unwrap().priority, Priority::High);
        assert_eq!(t.get(5).unwrap().due, "", "30-fevral yo'q");
        assert_eq!(t.add("keyingi").unwrap(), 6, "ID to'qnashmaydi");
    }
}
