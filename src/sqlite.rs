use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_double, c_int, c_void};
use std::path::Path;
use std::ptr;

#[repr(C)]
struct Sqlite3 {
    _private: [u8; 0],
}

#[repr(C)]
struct Sqlite3Stmt {
    _private: [u8; 0],
}

const SQLITE_OK: c_int = 0;
const SQLITE_ROW: c_int = 100;
const SQLITE_DONE: c_int = 101;
const SQLITE_NULL: c_int = 5;

extern "C" {
    fn sqlite3_open(filename: *const c_char, pp_db: *mut *mut Sqlite3) -> c_int;
    fn sqlite3_close(db: *mut Sqlite3) -> c_int;
    fn sqlite3_exec(
        db: *mut Sqlite3,
        sql: *const c_char,
        callback: Option<
            extern "C" fn(*mut c_void, c_int, *mut *mut c_char, *mut *mut c_char) -> c_int,
        >,
        arg: *mut c_void,
        errmsg: *mut *mut c_char,
    ) -> c_int;
    fn sqlite3_free(ptr: *mut c_void);
    fn sqlite3_errmsg(db: *mut Sqlite3) -> *const c_char;
    fn sqlite3_busy_timeout(db: *mut Sqlite3, ms: c_int) -> c_int;
    fn sqlite3_changes(db: *mut Sqlite3) -> c_int;
    fn sqlite3_prepare_v2(
        db: *mut Sqlite3,
        z_sql: *const c_char,
        n_byte: c_int,
        pp_stmt: *mut *mut Sqlite3Stmt,
        pz_tail: *mut *const c_char,
    ) -> c_int;
    fn sqlite3_bind_int64(stmt: *mut Sqlite3Stmt, idx: c_int, val: i64) -> c_int;
    fn sqlite3_bind_double(stmt: *mut Sqlite3Stmt, idx: c_int, val: c_double) -> c_int;
    fn sqlite3_bind_text(
        stmt: *mut Sqlite3Stmt,
        idx: c_int,
        val: *const c_char,
        n: c_int,
        destructor: isize,
    ) -> c_int;
    fn sqlite3_bind_null(stmt: *mut Sqlite3Stmt, idx: c_int) -> c_int;
    fn sqlite3_step(stmt: *mut Sqlite3Stmt) -> c_int;
    fn sqlite3_finalize(stmt: *mut Sqlite3Stmt) -> c_int;
    fn sqlite3_column_type(stmt: *mut Sqlite3Stmt, col: c_int) -> c_int;
    fn sqlite3_column_int64(stmt: *mut Sqlite3Stmt, col: c_int) -> i64;
    fn sqlite3_column_double(stmt: *mut Sqlite3Stmt, col: c_int) -> c_double;
    fn sqlite3_column_text(stmt: *mut Sqlite3Stmt, col: c_int) -> *const c_char;
}

const SQLITE_TRANSIENT: isize = -1;

#[derive(Debug, Clone)]
pub enum Val {
    Null,
    Int(i64),
    Real(f64),
    Text(String),
}

impl From<i64> for Val {
    fn from(v: i64) -> Self {
        Val::Int(v)
    }
}
impl From<i32> for Val {
    fn from(v: i32) -> Self {
        Val::Int(v as i64)
    }
}
impl From<f64> for Val {
    fn from(v: f64) -> Self {
        Val::Real(v)
    }
}
impl From<bool> for Val {
    fn from(v: bool) -> Self {
        Val::Int(if v { 1 } else { 0 })
    }
}
impl From<&str> for Val {
    fn from(v: &str) -> Self {
        Val::Text(v.to_string())
    }
}
impl From<String> for Val {
    fn from(v: String) -> Self {
        Val::Text(v)
    }
}
impl From<&String> for Val {
    fn from(v: &String) -> Self {
        Val::Text(v.clone())
    }
}
impl<T: Into<Val>> From<Option<T>> for Val {
    fn from(v: Option<T>) -> Self {
        match v {
            Some(inner) => inner.into(),
            None => Val::Null,
        }
    }
}

pub struct Db {
    raw: *mut Sqlite3,
}

// Safety: Db is always guarded by a std::sync::Mutex when shared across threads.
unsafe impl Send for Db {}

impl Drop for Db {
    fn drop(&mut self) {
        if !self.raw.is_null() {
            unsafe {
                sqlite3_close(self.raw);
            }
        }
    }
}

pub struct Row {
    stmt: *mut Sqlite3Stmt,
}

impl Row {
    pub fn get_i64(&self, idx: usize) -> i64 {
        unsafe { sqlite3_column_int64(self.stmt, idx as c_int) }
    }

    pub fn get_opt_i64(&self, idx: usize) -> Option<i64> {
        unsafe {
            if sqlite3_column_type(self.stmt, idx as c_int) == SQLITE_NULL {
                None
            } else {
                Some(sqlite3_column_int64(self.stmt, idx as c_int))
            }
        }
    }

    pub fn get_f64(&self, idx: usize) -> f64 {
        unsafe { sqlite3_column_double(self.stmt, idx as c_int) }
    }

    pub fn get_bool(&self, idx: usize) -> bool {
        self.get_i64(idx) != 0
    }

    pub fn get_str(&self, idx: usize) -> String {
        unsafe {
            let ptr = sqlite3_column_text(self.stmt, idx as c_int);
            if ptr.is_null() {
                String::new()
            } else {
                CStr::from_ptr(ptr).to_string_lossy().into_owned()
            }
        }
    }

    pub fn get_opt_str(&self, idx: usize) -> Option<String> {
        unsafe {
            if sqlite3_column_type(self.stmt, idx as c_int) == SQLITE_NULL {
                return None;
            }
            let ptr = sqlite3_column_text(self.stmt, idx as c_int);
            if ptr.is_null() {
                None
            } else {
                Some(CStr::from_ptr(ptr).to_string_lossy().into_owned())
            }
        }
    }
}

impl Db {
    pub fn open<P: AsRef<Path>>(path: P) -> Result<Self, String> {
        if let Some(parent) = path.as_ref().parent() {
            if !parent.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(parent);
            }
        }
        let path_str = path.as_ref().to_string_lossy();
        let c_path = CString::new(path_str.as_ref()).map_err(|e| e.to_string())?;
        let mut raw: *mut Sqlite3 = ptr::null_mut();
        let rc = unsafe { sqlite3_open(c_path.as_ptr(), &mut raw) };
        if rc != SQLITE_OK {
            let msg = if raw.is_null() {
                format!("sqlite3_open failed with code {}", rc)
            } else {
                let err = unsafe {
                    CStr::from_ptr(sqlite3_errmsg(raw))
                        .to_string_lossy()
                        .into_owned()
                };
                unsafe {
                    sqlite3_close(raw);
                }
                err
            };
            return Err(msg);
        }
        unsafe {
            sqlite3_busy_timeout(raw, 5000);
        }
        Ok(Db { raw })
    }

    fn last_error(&self) -> String {
        unsafe {
            let ptr = sqlite3_errmsg(self.raw);
            if ptr.is_null() {
                "Unknown SQLite error".into()
            } else {
                CStr::from_ptr(ptr).to_string_lossy().into_owned()
            }
        }
    }

    pub fn execute_batch(&self, sql: &str) -> Result<(), String> {
        let c_sql = CString::new(sql).map_err(|e| e.to_string())?;
        let mut errmsg: *mut c_char = ptr::null_mut();
        let rc =
            unsafe { sqlite3_exec(self.raw, c_sql.as_ptr(), None, ptr::null_mut(), &mut errmsg) };
        if rc != SQLITE_OK {
            let msg = if errmsg.is_null() {
                self.last_error()
            } else {
                let s = unsafe { CStr::from_ptr(errmsg).to_string_lossy().into_owned() };
                unsafe {
                    sqlite3_free(errmsg as *mut c_void);
                }
                s
            };
            return Err(msg);
        }
        Ok(())
    }

    fn prepare_and_bind(&self, sql: &str, params: &[Val]) -> Result<*mut Sqlite3Stmt, String> {
        let c_sql = CString::new(sql).map_err(|e| e.to_string())?;
        let mut stmt: *mut Sqlite3Stmt = ptr::null_mut();
        let rc =
            unsafe { sqlite3_prepare_v2(self.raw, c_sql.as_ptr(), -1, &mut stmt, ptr::null_mut()) };
        if rc != SQLITE_OK {
            return Err(format!(
                "SQL prepare error ({}): {}",
                self.last_error(),
                sql
            ));
        }
        for (i, val) in params.iter().enumerate() {
            let idx = (i + 1) as c_int;
            let brc = unsafe {
                match val {
                    Val::Null => sqlite3_bind_null(stmt, idx),
                    Val::Int(n) => sqlite3_bind_int64(stmt, idx, *n),
                    Val::Real(f) => sqlite3_bind_double(stmt, idx, *f),
                    Val::Text(s) => sqlite3_bind_text(
                        stmt,
                        idx,
                        s.as_ptr() as *const c_char,
                        s.len() as c_int,
                        SQLITE_TRANSIENT,
                    ),
                }
            };
            if brc != SQLITE_OK {
                unsafe {
                    sqlite3_finalize(stmt);
                }
                return Err(format!("SQL bind error: {}", self.last_error()));
            }
        }
        Ok(stmt)
    }

    pub fn execute(&self, sql: &str, params: &[Val]) -> Result<usize, String> {
        let stmt = self.prepare_and_bind(sql, params)?;
        let rc = unsafe { sqlite3_step(stmt) };
        let changes = unsafe { sqlite3_changes(self.raw) } as usize;
        unsafe {
            sqlite3_finalize(stmt);
        }
        if rc != SQLITE_DONE && rc != SQLITE_ROW {
            return Err(format!(
                "SQL execute error ({}): {}",
                self.last_error(),
                sql
            ));
        }
        Ok(changes)
    }

    pub fn query_map<T, F>(&self, sql: &str, params: &[Val], mut f: F) -> Result<Vec<T>, String>
    where
        F: FnMut(&Row) -> T,
    {
        let stmt = self.prepare_and_bind(sql, params)?;
        let mut results = Vec::new();
        loop {
            let rc = unsafe { sqlite3_step(stmt) };
            match rc {
                SQLITE_ROW => {
                    let row = Row { stmt };
                    results.push(f(&row));
                }
                SQLITE_DONE => break,
                _ => {
                    unsafe {
                        sqlite3_finalize(stmt);
                    }
                    return Err(format!("SQL query error ({}): {}", self.last_error(), sql));
                }
            }
        }
        unsafe {
            sqlite3_finalize(stmt);
        }
        Ok(results)
    }

    pub fn query_one<T, F>(&self, sql: &str, params: &[Val], f: F) -> Result<Option<T>, String>
    where
        F: FnMut(&Row) -> T,
    {
        let mut rows = self.query_map(sql, params, f)?;
        Ok(if rows.is_empty() {
            None
        } else {
            Some(rows.remove(0))
        })
    }
}
