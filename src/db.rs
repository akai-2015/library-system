// 数据层：SQLite + 业务规则。界面之外的逻辑全在这里，便于自检。
use chrono::{Duration, Local, NaiveDate};
use rusqlite::{params, Connection};
use std::path::{Path, PathBuf};

pub const LOAN_DAYS: i64 = 30;
pub const MAX_BORROW: i64 = 5;
pub const FINE_PER_DAY: f64 = 0.5;

// ---------------------------------------------------------------- 日期
pub fn today() -> String {
    Local::now().date_naive().format("%Y-%m-%d").to_string()
}

pub fn add_days(d: &str, n: i64) -> String {
    match NaiveDate::parse_from_str(d, "%Y-%m-%d") {
        Ok(v) => (v + Duration::days(n)).format("%Y-%m-%d").to_string(),
        Err(_) => d.to_string(),
    }
}

pub fn diff_days(a: &str, b: &str) -> i64 {
    let pa = NaiveDate::parse_from_str(a, "%Y-%m-%d");
    let pb = NaiveDate::parse_from_str(b, "%Y-%m-%d");
    match (pa, pb) {
        (Ok(a), Ok(b)) => (b - a).num_days(),
        _ => 0,
    }
}

pub fn money(v: f64) -> String {
    format!("¥{:.2}", v)
}

// ---------------------------------------------------------------- 模型
#[derive(Clone, Default)]
pub struct Book {
    pub id: String,
    pub title: String,
    pub author: String,
    pub isbn: String,
    pub cat: String,
    pub total: i64,
    pub out: i64,
}

impl Book {
    pub fn avail(&self) -> i64 {
        (self.total - self.out).max(0)
    }
}

#[derive(Clone, Default)]
pub struct Reader {
    pub id: String,
    pub name: String,
    pub no: String,
    pub kind: String,
    pub phone: String,
    pub active: bool,
    pub out: i64,
}

#[derive(Clone, Default)]
pub struct Loan {
    pub id: String,
    pub book_id: String,
    pub reader_id: String,
    pub borrow_at: String,
    pub due_at: String,
    pub return_at: Option<String>,
    pub renewed: i64,
    pub fine: f64,
    pub book_title: String,
    pub reader_name: String,
}

impl Loan {
    pub fn is_overdue(&self) -> bool {
        self.return_at.is_none() && self.due_at.as_str() < today().as_str()
    }
    pub fn overdue_days(&self) -> i64 {
        if self.return_at.is_some() {
            return 0;
        }
        (diff_days(&self.due_at, &today())).max(0)
    }
}

#[derive(Clone, Default)]
pub struct Stats {
    pub total_copies: i64,
    pub kinds: i64,
    pub readers: i64,
    pub frozen: i64,
    pub onloan: i64,
    pub overdue: i64,
    pub fines: f64,
    pub out_today: i64,
    pub back_today: i64,
}

// ---------------------------------------------------------------- 数据库
pub struct Db {
    pub conn: Connection,
    pub path: PathBuf,
}

impl Db {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA journal_mode=WAL;
             CREATE TABLE IF NOT EXISTS books(
               id TEXT PRIMARY KEY, title TEXT NOT NULL, author TEXT DEFAULT '',
               isbn TEXT DEFAULT '', cat TEXT DEFAULT '未分类', total INTEGER NOT NULL DEFAULT 1);
             CREATE TABLE IF NOT EXISTS readers(
               id TEXT PRIMARY KEY, name TEXT NOT NULL, no TEXT UNIQUE NOT NULL,
               type TEXT DEFAULT '学生', phone TEXT DEFAULT '', status TEXT DEFAULT 'active');
             CREATE TABLE IF NOT EXISTS loans(
               id TEXT PRIMARY KEY, book_id TEXT NOT NULL, reader_id TEXT NOT NULL,
               borrow_at TEXT NOT NULL, due_at TEXT NOT NULL, return_at TEXT,
               renewed INTEGER DEFAULT 0, fine REAL DEFAULT 0);
             CREATE INDEX IF NOT EXISTS idx_loans_book ON loans(book_id);
             CREATE INDEX IF NOT EXISTS idx_loans_reader ON loans(reader_id);",
        )?;
        let mut db = Db { conn, path: path.to_path_buf() };
        if db.count("books")? == 0 {
            db.seed_demo()?;
        }
        Ok(db)
    }

    fn count(&self, table: &str) -> rusqlite::Result<i64> {
        self.conn.query_row(&format!("SELECT COUNT(*) FROM {}", table), [], |r| r.get(0))
    }

    pub fn seed_demo(&mut self) -> rusqlite::Result<()> {
        let t = today();
        let books: [(&str, &str, &str, &str, &str, i64); 10] = [
            ("B001", "三体", "刘慈欣", "9787536692930", "科幻", 4),
            ("B002", "活着", "余华", "9787506365437", "文学", 3),
            ("B003", "人类简史", "尤瓦尔·赫拉利", "9787508647357", "历史", 2),
            ("B004", "深入理解计算机系统", "R. Bryant", "9787111544937", "计算机", 2),
            ("B005", "代码整洁之道", "Robert C. Martin", "9787115216878", "计算机", 3),
            ("B006", "解忧杂货店", "东野圭吾", "9787544270878", "文学", 2),
            ("B007", "万历十五年", "黄仁宇", "9787101052039", "历史", 2),
            ("B008", "算法导论", "T. Cormen", "9787111407010", "计算机", 3),
            ("B009", "时间简史", "史蒂芬·霍金", "9787535732309", "科普", 2),
            ("B010", "刻意练习", "A. Ericsson", "9787213074360", "科普", 1),
        ];
        for b in books {
            self.conn.execute(
                "INSERT INTO books(id,title,author,isbn,cat,total) VALUES(?,?,?,?,?,?)",
                params![b.0, b.1, b.2, b.3, b.4, b.5],
            )?;
        }
        let readers: [(&str, &str, &str, &str, &str, &str); 4] = [
            ("R001", "张明", "S2023001", "学生", "13800000001", "active"),
            ("R002", "李婷", "T2020017", "教师", "13800000002", "active"),
            ("R003", "王建国", "S2022045", "学生", "13800000003", "active"),
            ("R004", "陈曦", "S2023012", "学生", "13800000004", "frozen"),
        ];
        for r in readers {
            self.conn.execute(
                "INSERT INTO readers(id,name,no,type,phone,status) VALUES(?,?,?,?,?,?)",
                params![r.0, r.1, r.2, r.3, r.4, r.5],
            )?;
        }
        // 6 条借阅：4 在借（含 1 条逾期）、2 已归还
        let loans: [(&str, &str, &str, i64, Option<&str>); 6] = [
            ("L0001", "B001", "R001", -72, Some("-72")),
            ("L0002", "B003", "R003", -3, None),
            ("L0003", "B005", "R001", -8, None),
            ("L0004", "B002", "R002", -40, None),
            ("L0005", "B004", "R003", -90, Some("-88")),
            ("L0006", "B006", "R002", -1, None),
        ];
        for (i, (id, book, reader, bor, back)) in loans.iter().enumerate() {
            let borrow_at = add_days(&t, *bor);
            let due_at = add_days(&borrow_at, LOAN_DAYS);
            let return_at = back.map(|d| add_days(&t, d.parse::<i64>().unwrap_or(0)));
            let fine = match &return_at {
                Some(r) => {
                    let late = (diff_days(&due_at, r)).max(0);
                    late as f64 * FINE_PER_DAY
                }
                None => 0.0,
            };
            self.conn.execute(
                "INSERT INTO loans(id,book_id,reader_id,borrow_at,due_at,return_at,renewed,fine)
                 VALUES(?,?,?,?,?,?,0,?)",
                params![id, book, reader, borrow_at, due_at, return_at, fine],
            )?;
            let _ = i;
        }
        Ok(())
    }

    pub fn reset_demo(&mut self) -> rusqlite::Result<()> {
        self.conn.execute_batch(
            "DELETE FROM loans; DELETE FROM books; DELETE FROM readers;",
        )?;
        self.seed_demo()
    }

    // ------------------------------------------------------------ 查询
    pub fn books(&self, q: &str) -> Vec<Book> {
        let like = format!("%{}%", q.trim());
        let mut stmt = self
            .conn
            .prepare(
                "SELECT b.id,b.title,b.author,b.isbn,b.cat,b.total,
                        (SELECT COUNT(*) FROM loans l WHERE l.book_id=b.id AND l.return_at IS NULL) out
                 FROM books b
                 WHERE b.title LIKE ?1 OR b.author LIKE ?1 OR b.isbn LIKE ?1 OR b.cat LIKE ?1
                 ORDER BY b.id",
            )
            .expect("books stmt");
        let rows = stmt
            .query_map(params![like], |r| {
                Ok(Book {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    author: r.get(2)?,
                    isbn: r.get(3)?,
                    cat: r.get(4)?,
                    total: r.get(5)?,
                    out: r.get(6)?,
                })
            })
            .expect("books query");
        rows.filter_map(|x| x.ok()).collect()
    }

    pub fn readers(&self, q: &str) -> Vec<Reader> {
        let like = format!("%{}%", q.trim());
        let mut stmt = self
            .conn
            .prepare(
                "SELECT r.id,r.name,r.no,r.type,r.phone,r.status,
                        (SELECT COUNT(*) FROM loans l WHERE l.reader_id=r.id AND l.return_at IS NULL) out
                 FROM readers r
                 WHERE r.name LIKE ?1 OR r.no LIKE ?1 OR r.type LIKE ?1 OR r.phone LIKE ?1
                 ORDER BY r.id",
            )
            .expect("readers stmt");
        let rows = stmt
            .query_map(params![like], |r| {
                let status: String = r.get(5)?;
                Ok(Reader {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    no: r.get(2)?,
                    kind: r.get(3)?,
                    phone: r.get(4)?,
                    active: status == "active",
                    out: r.get(6)?,
                })
            })
            .expect("readers query");
        rows.filter_map(|x| x.ok()).collect()
    }

    fn map_loan(r: &rusqlite::Row) -> rusqlite::Result<Loan> {
        Ok(Loan {
            id: r.get(0)?,
            book_id: r.get(1)?,
            reader_id: r.get(2)?,
            borrow_at: r.get(3)?,
            due_at: r.get(4)?,
            return_at: r.get(5)?,
            renewed: r.get(6)?,
            fine: r.get(7)?,
            book_title: r.get(8)?,
            reader_name: r.get(9)?,
        })
    }

    pub fn loans(&self, only_active: bool) -> Vec<Loan> {
        let sql = format!(
            "SELECT l.id,l.book_id,l.reader_id,l.borrow_at,l.due_at,l.return_at,l.renewed,l.fine,
                    COALESCE(b.title,'—'), COALESCE(r.name,'—')
             FROM loans l LEFT JOIN books b ON b.id=l.book_id LEFT JOIN readers r ON r.id=l.reader_id
             {}
             ORDER BY (l.return_at IS NOT NULL), l.due_at ASC, l.id",
            if only_active { "WHERE l.return_at IS NULL" } else { "" }
        );
        let mut stmt = self.conn.prepare(&sql).expect("loans stmt");
        let rows = stmt.query_map([], Self::map_loan).expect("loans query");
        rows.filter_map(|x| x.ok()).collect()
    }

    pub fn recent(&self, n: usize) -> Vec<Loan> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT l.id,l.book_id,l.reader_id,l.borrow_at,l.due_at,l.return_at,l.renewed,l.fine,
                        COALESCE(b.title,'—'), COALESCE(r.name,'—')
                 FROM loans l LEFT JOIN books b ON b.id=l.book_id LEFT JOIN readers r ON r.id=l.reader_id
                 ORDER BY COALESCE(l.return_at, l.borrow_at) DESC, l.id DESC LIMIT ?1",
            )
            .expect("recent stmt");
        let rows = stmt.query_map(params![n as i64], Self::map_loan).expect("recent query");
        rows.filter_map(|x| x.ok()).collect()
    }

    pub fn avail(&self, book_id: &str) -> i64 {
        let total: i64 = self
            .conn
            .query_row("SELECT total FROM books WHERE id=?1", params![book_id], |r| r.get(0))
            .unwrap_or(0);
        let out: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM loans WHERE book_id=?1 AND return_at IS NULL",
                params![book_id],
                |r| r.get(0),
            )
            .unwrap_or(0);
        (total - out).max(0)
    }

    pub fn stats(&self) -> Stats {
        let t = today();
        Stats {
            total_copies: self
                .conn
                .query_row("SELECT COALESCE(SUM(total),0) FROM books", [], |r| r.get(0))
                .unwrap_or(0),
            kinds: self.count("books").unwrap_or(0),
            readers: self.count("readers").unwrap_or(0),
            frozen: self
                .conn
                .query_row("SELECT COUNT(*) FROM readers WHERE status<>'active'", [], |r| r.get(0))
                .unwrap_or(0),
            onloan: self
                .conn
                .query_row("SELECT COUNT(*) FROM loans WHERE return_at IS NULL", [], |r| r.get(0))
                .unwrap_or(0),
            overdue: self.loans(true).iter().filter(|l| l.is_overdue()).count() as i64,
            fines: self
                .conn
                .query_row("SELECT COALESCE(SUM(fine),0) FROM loans", [], |r| r.get(0))
                .unwrap_or(0.0),
            out_today: self
                .conn
                .query_row(
                    "SELECT COUNT(*) FROM loans WHERE borrow_at=?1",
                    params![t],
                    |r| r.get(0),
                )
                .unwrap_or(0),
            back_today: self
                .conn
                .query_row(
                    "SELECT COUNT(*) FROM loans WHERE return_at=?1",
                    params![t],
                    |r| r.get(0),
                )
                .unwrap_or(0),
        }
    }

    pub fn cat_dist(&self) -> Vec<(String, i64)> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT cat, SUM(total) n FROM books GROUP BY cat ORDER BY n DESC, cat",
            )
            .expect("cat stmt");
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))
            .expect("cat query");
        rows.filter_map(|x| x.ok()).collect()
    }

    pub fn hot_books(&self, n: usize) -> Vec<(String, i64)> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT b.title, COUNT(l.id) c FROM loans l JOIN books b ON b.id=l.book_id
                 GROUP BY l.book_id ORDER BY c DESC, b.id LIMIT ?1",
            )
            .expect("hot stmt");
        let rows = stmt
            .query_map(params![n as i64], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))
            .expect("hot query");
        rows.filter_map(|x| x.ok()).collect()
    }

    // ------------------------------------------------------------ 业务规则
    pub fn borrow_block(&self, book_id: &str, reader_id: &str) -> Option<String> {
        let (status, name): (String, String) = self
            .conn
            .query_row(
                "SELECT status, name FROM readers WHERE id=?1",
                params![reader_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap_or(("active".into(), "该读者".into()));
        if status != "active" {
            return Some(format!("读者「{}」已冻结，不能借书", name));
        }
        let has_overdue = self
            .loans(true)
            .iter()
            .any(|l| l.reader_id == reader_id && l.is_overdue());
        if has_overdue {
            return Some("该读者有逾期未还图书，需先归还".into());
        }
        let out = self
            .loans(true)
            .iter()
            .filter(|l| l.reader_id == reader_id)
            .count() as i64;
        if out >= MAX_BORROW {
            return Some(format!("该读者在借已达上限 {} 册", MAX_BORROW));
        }
        if self.avail(book_id) <= 0 {
            return Some("该书已全部借出，暂无可借册数".into());
        }
        if self
            .loans(true)
            .iter()
            .any(|l| l.reader_id == reader_id && l.book_id == book_id)
        {
            let title: String = self
                .conn
                .query_row("SELECT title FROM books WHERE id=?1", params![book_id], |r| r.get(0))
                .unwrap_or_default();
            return Some(format!("该读者已借《{}》且未归还", title));
        }
        None
    }

    pub fn borrow(&mut self, book_id: &str, reader_id: &str) -> Result<String, String> {
        if let Some(msg) = self.borrow_block(book_id, reader_id) {
            return Err(msg);
        }
        let id = self.next_id("loans", "L", 4);
        let borrow_at = today();
        let due_at = add_days(&borrow_at, LOAN_DAYS);
        self.conn
            .execute(
                "INSERT INTO loans(id,book_id,reader_id,borrow_at,due_at,renewed,fine)
                 VALUES(?,?,?,?,?,0,0)",
                params![id, book_id, reader_id, borrow_at, due_at],
            )
            .map_err(|e| e.to_string())?;
        Ok(due_at)
    }

    pub fn renew(&mut self, loan_id: &str) -> Result<String, String> {
        let loan = self
            .loans(false)
            .into_iter()
            .find(|l| l.id == loan_id)
            .ok_or("记录不存在")?;
        if loan.return_at.is_some() {
            return Err("该笔已归还，无需续借".into());
        }
        if loan.is_overdue() {
            return Err("已逾期，不能续借，请先归还".into());
        }
        if loan.renewed >= 1 {
            return Err("每笔只可续借 1 次".into());
        }
        let due = add_days(&loan.due_at, LOAN_DAYS);
        self.conn
            .execute(
                "UPDATE loans SET due_at=?1, renewed=renewed+1 WHERE id=?2",
                params![due, loan_id],
            )
            .map_err(|e| e.to_string())?;
        Ok(due)
    }

    pub fn return_loan(&mut self, loan_id: &str) -> Result<(i64, f64), String> {
        let loan = self
            .loans(false)
            .into_iter()
            .find(|l| l.id == loan_id)
            .ok_or("记录不存在")?;
        if loan.return_at.is_some() {
            return Err("该笔已归还".into());
        }
        let t = today();
        let late = (diff_days(&loan.due_at, &t)).max(0);
        let fine = late as f64 * FINE_PER_DAY;
        self.conn
            .execute(
                "UPDATE loans SET return_at=?1, fine=?2 WHERE id=?3",
                params![t, fine, loan_id],
            )
            .map_err(|e| e.to_string())?;
        Ok((late, fine))
    }

    // ------------------------------------------------------------ 增删改
    fn next_id(&self, table: &str, prefix: &str, width: usize) -> String {
        let n: i64 = self
            .conn
            .query_row(&format!("SELECT COUNT(*) FROM {}", table), [], |r| r.get(0))
            .unwrap_or(0);
        let mut i = n + 1;
        loop {
            let id = format!("{}{:0width$}", prefix, i, width = width);
            let exists: i64 = self
                .conn
                .query_row(
                    &format!("SELECT COUNT(*) FROM {} WHERE id=?1", table),
                    params![id],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            if exists == 0 {
                return id;
            }
            i += 1;
        }
    }

    pub fn save_book(
        &mut self,
        id: Option<&str>,
        title: &str,
        author: &str,
        isbn: &str,
        cat: &str,
        total: i64,
    ) -> Result<(), String> {
        if title.trim().is_empty() {
            return Err("书名不能为空".into());
        }
        if total <= 0 {
            return Err("馆藏册数至少为 1".into());
        }
        match id {
            Some(id) => {
                let out: i64 = self
                    .conn
                    .query_row(
                        "SELECT COUNT(*) FROM loans WHERE book_id=?1 AND return_at IS NULL",
                        params![id],
                        |r| r.get(0),
                    )
                    .unwrap_or(0);
                if total < out {
                    return Err(format!("已有 {} 册在借，册数不能小于在借数", out));
                }
                self.conn
                    .execute(
                        "UPDATE books SET title=?1,author=?2,isbn=?3,cat=?4,total=?5 WHERE id=?6",
                        params![title.trim(), author.trim(), isbn.trim(), cat.trim(), total, id],
                    )
                    .map_err(|e| e.to_string())?;
            }
            None => {
                let nid = self.next_id("books", "B", 3);
                self.conn
                    .execute(
                        "INSERT INTO books(id,title,author,isbn,cat,total) VALUES(?,?,?,?,?,?)",
                        params![nid, title.trim(), author.trim(), isbn.trim(), cat.trim(), total],
                    )
                    .map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }

    pub fn delete_book(&mut self, id: &str) -> Result<(), String> {
        let out: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM loans WHERE book_id=?1 AND return_at IS NULL",
                params![id],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if out > 0 {
            return Err("该书仍有未归还记录，不能删除".into());
        }
        self.conn
            .execute("DELETE FROM books WHERE id=?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn save_reader(
        &mut self,
        id: Option<&str>,
        name: &str,
        no: &str,
        kind: &str,
        phone: &str,
        active: bool,
    ) -> Result<(), String> {
        if name.trim().is_empty() {
            return Err("姓名不能为空".into());
        }
        if no.trim().is_empty() {
            return Err("证件号不能为空".into());
        }
        let dup: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM readers WHERE no=?1 AND id<>?2",
                params![no.trim(), id.unwrap_or("")],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if dup > 0 {
            return Err("证件号已存在".into());
        }
        let status = if active { "active" } else { "frozen" };
        match id {
            Some(id) => {
                self.conn
                    .execute(
                        "UPDATE readers SET name=?1,no=?2,type=?3,phone=?4,status=?5 WHERE id=?6",
                        params![name.trim(), no.trim(), kind.trim(), phone.trim(), status, id],
                    )
                    .map_err(|e| e.to_string())?;
            }
            None => {
                let nid = self.next_id("readers", "R", 3);
                self.conn
                    .execute(
                        "INSERT INTO readers(id,name,no,type,phone,status) VALUES(?,?,?,?,?,?)",
                        params![nid, name.trim(), no.trim(), kind.trim(), phone.trim(), status],
                    )
                    .map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }

    pub fn delete_reader(&mut self, id: &str) -> Result<(), String> {
        let out: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM loans WHERE reader_id=?1 AND return_at IS NULL",
                params![id],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if out > 0 {
            return Err("该读者仍有未归还图书，不能删除".into());
        }
        self.conn
            .execute("DELETE FROM readers WHERE id=?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    // ------------------------------------------------------------ 导出 / 备份
    pub fn export_csv(&self, path: &Path) -> Result<usize, String> {
        let rows = self.loans(false);
        let mut out = String::from("记录号,读者,图书,借出日,应还日,归还日,状态,续借,罚金\n");
        for l in &rows {
            let state = match &l.return_at {
                Some(_) => "已归还".to_string(),
                None if l.is_overdue() => format!("逾期 {} 天", l.overdue_days()),
                None => "在借".to_string(),
            };
            let next = |s: &str| s.replace(',', "，");
            out.push_str(&format!(
                "{},{},{},{},{},{},{},{},{:.2}\n",
                l.id,
                next(&l.reader_name),
                next(&l.book_title),
                l.borrow_at,
                l.due_at,
                l.return_at.clone().unwrap_or_default(),
                state,
                l.renewed,
                l.fine
            ));
        }
        // 加 BOM，Excel 打开不乱码
        let mut bytes = vec![0xEF, 0xBB, 0xBF];
        bytes.extend_from_slice(out.as_bytes());
        std::fs::write(path, bytes).map_err(|e| e.to_string())?;
        Ok(rows.len())
    }

    pub fn backup(&self, path: &Path) -> Result<(), String> {
        self.conn
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| r.get::<_, i64>(0))
            .map_err(|e| e.to_string())?;
        std::fs::copy(&self.path, path).map_err(|e| e.to_string())?;
        Ok(())
    }
}

// ---------------------------------------------------------------- 自检
pub fn selftest(dir: &Path) -> (bool, String) {
    let mut lines: Vec<String> = Vec::new();
    let mut ok = true;
    let mut check = |name: &str, pass: bool, detail: String| {
        if !pass {
            ok = false;
        }
        let d = detail.replace('\\', "\\\\").replace('"', "\\\"");
        lines.push(format!("  \"{}\": {{\"pass\": {}, \"v\": \"{}\"}}", name, pass, d));
    };

    let db_path = dir.join("selftest.db");
    for suffix in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{}", db_path.display(), suffix));
    }
    let mut db = match Db::open(&db_path) {
        Ok(d) => d,
        Err(e) => return (false, format!("{{\"ok\": false, \"error\": \"{}\"}}", e)),
    };

    let st = db.stats();
    check("seed_books", st.kinds == 10, format!("{}", st.kinds));
    check("seed_readers", st.readers == 4, format!("{}", st.readers));
    check("seed_loans", db.loans(false).len() == 6, format!("{}", db.loans(false).len()));
    check("onloan", st.onloan == 4, format!("{}", st.onloan));
    check("overdue_count", st.overdue == 1, format!("{}", st.overdue));
    check("avail_B001", db.avail("B001") == 4, format!("{}", db.avail("B001")));

    let err_frozen = db.borrow_block("B001", "R004").unwrap_or_default();
    check("block_frozen", err_frozen.contains("冻结"), err_frozen.clone());
    let err_dup = db.borrow_block("B005", "R001").unwrap_or_default();
    check("block_dup", err_dup.contains("未归还"), err_dup.clone());
    let err_overdue = db.borrow_block("B001", "R002").unwrap_or_default();
    check("block_overdue", err_overdue.contains("逾期"), err_overdue.clone());
    check("allow_normal", db.borrow_block("B007", "R001").is_none(), "可借".into());

    let due = db.borrow("B007", "R001").unwrap_or_default();
    check("borrow_due_30", due == add_days(&today(), LOAN_DAYS), due.clone());
    check("avail_B007_after_borrow", db.avail("B007") == 1, format!("{}", db.avail("B007")));

    let new_loan = db.loans(true).into_iter().find(|l| l.book_id == "B007").unwrap();
    let renew_due = db.renew(&new_loan.id).unwrap_or_default();
    check("renew_plus_30", renew_due == add_days(&today(), LOAN_DAYS * 2), renew_due);
    check("renew_twice_blocked", db.renew(&new_loan.id).is_err(), "第二次被拒".into());

    let (late, fine) = db.return_loan(&new_loan.id).unwrap_or((0, 0.0));
    check("return_ontime", late == 0 && fine == 0.0, format!("逾期{}天 罚金{}", late, fine));
    check("avail_B007_after_return", db.avail("B007") == 2, format!("{}", db.avail("B007")));

    let od = db.loans(true).into_iter().find(|l| l.id == "L0004");
    match od {
        Some(l) => {
            let expect = l.overdue_days() as f64 * FINE_PER_DAY;
            let (d, f) = db.return_loan("L0004").unwrap_or((0, 0.0));
            check(
                "overdue_fine",
                d == l.overdue_days() && (f - expect).abs() < 0.001,
                format!("逾期{}天 罚金{:.2}", d, f),
            );
        }
        None => check("overdue_fine", false, "找不到逾期样例".into()),
    }

    check("delete_book_blocked", db.delete_book("B003").is_err(), "有在借不可删".into());
    check("delete_reader_blocked", db.delete_reader("R001").is_err(), "有在借不可删".into());

    let csv_path = dir.join("selftest.csv");
    let n = db.export_csv(&csv_path).unwrap_or(0);
    check("csv_rows", n == db.loans(false).len(), format!("{} 行", n));
    let bak = dir.join("selftest_backup.db");
    check("backup_ok", db.backup(&bak).is_ok() && bak.exists(), "已备份".into());

    check("stats_snapshot", st.total_copies == 24, format!("{} 册", st.total_copies));

    let json = format!("{{\n  \"ok\": {},\n{}\n}}", ok, lines.join(",\n"));
    (ok, json)
}



