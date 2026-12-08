//! RFC-4180-style CSV reader: quoted fields, escaped quotes, embedded
//! newlines, CRLF line endings and an optional UTF-8 BOM.

use std::collections::HashMap;

/// A parsed CSV table with header-based column lookup.
#[derive(Debug)]
pub struct Table {
    index: HashMap<String, usize>,
    pub rows: Vec<Vec<String>>,
}

impl Table {
    pub fn parse(text: &str) -> Result<Table, String> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let mut records = parse_records(text).into_iter();
        let header = records.next().ok_or_else(|| "empty CSV input".to_string())?;
        let mut index = HashMap::new();
        for (i, h) in header.iter().enumerate() {
            index.entry(h.trim().to_string()).or_insert(i);
        }
        let rows = records
            .filter(|r| r.iter().any(|f| !f.trim().is_empty()))
            .collect();
        Ok(Table { index, rows })
    }

    /// Fail fast if any of the named columns is missing.
    pub fn require(&self, columns: &[&str]) -> Result<(), String> {
        let missing: Vec<&str> = columns
            .iter()
            .copied()
            .filter(|c| !self.index.contains_key(*c))
            .collect();
        if missing.is_empty() {
            Ok(())
        } else {
            Err(format!("missing required column(s): {}", missing.join(", ")))
        }
    }

    /// Trimmed value of `column` in `row`, or "" if absent.
    pub fn value<'a>(&self, row: &'a [String], column: &str) -> &'a str {
        self.index
            .get(column)
            .and_then(|&i| row.get(i))
            .map(|s| s.trim())
            .unwrap_or("")
    }
}

/// Split CSV text into records of fields.
pub fn parse_records(text: &str) -> Vec<Vec<String>> {
    let mut records = Vec::new();
    let mut record: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = text.chars().peekable();

    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    field.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(c);
            }
            continue;
        }
        match c {
            '"' => in_quotes = true,
            ',' => record.push(std::mem::take(&mut field)),
            '\r' => {}
            '\n' => {
                record.push(std::mem::take(&mut field));
                records.push(std::mem::take(&mut record));
            }
            _ => field.push(c),
        }
    }
    if !field.is_empty() || !record.is_empty() {
        record.push(field);
        records.push(record);
    }
    records
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_quotes_commas_and_newlines() {
        let recs = parse_records("a,\"b, \"\"c\"\"\",d\r\n\"multi\nline\",x,\n");
        assert_eq!(recs[0], vec!["a", "b, \"c\"", "d"]);
        assert_eq!(recs[1], vec!["multi\nline", "x", ""]);
    }

    #[test]
    fn table_strips_bom_and_looks_up_columns() {
        let t = Table::parse("\u{feff}ID,Name\n1,\"Neymar Jr\"\n\n2,Alisson\n").unwrap();
        assert!(t.require(&["ID", "Name"]).is_ok());
        assert!(t.require(&["Club"]).is_err());
        assert_eq!(t.rows.len(), 2);
        assert_eq!(t.value(&t.rows[0], "Name"), "Neymar Jr");
        assert_eq!(t.value(&t.rows[0], "Missing"), "");
    }
}
