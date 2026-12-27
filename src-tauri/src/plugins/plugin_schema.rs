use std::collections::{HashMap, HashSet};

use super::plugin_error::PluginError;

/// 解析 schema 得到的白名单信息。
#[derive(Debug, Clone, Default)]
pub struct PluginSchema {
    /// 表名 → 列名集合（含 id）
    pub tables: HashMap<String, HashSet<String>>,
}

impl PluginSchema {
    /// 极简 schema 解析：只处理 `CREATE TABLE [IF NOT EXISTS] name ( col TYPE ..., ... )`。
    pub fn parse_schema(stmts: &[String]) -> Result<PluginSchema, PluginError> {
        let mut tables: HashMap<String, HashSet<String>> = HashMap::new();

        for raw in stmts {
            let s = raw.trim();
            let upper = s.to_uppercase();
            if !upper.starts_with("CREATE TABLE") {
                return Err(PluginError::custom(format!(
                    "只支持 CREATE TABLE 语句: {}",
                    s
                )));
            }

            // 找第一个 '(' 和最后一个 ')'
            let lparen = s
                .find('(')
                .ok_or_else(|| PluginError::custom(format!("缺少左括号: {}", s)))?;
            let rparen = s
                .rfind(')')
                .ok_or_else(|| PluginError::custom(format!("缺少右括号: {}", s)))?;

            if rparen <= lparen {
                return Err(PluginError::custom(format!("括号位置异常: {}", s)));
            }

            // 表名：'CREATE TABLE' 与 '(' 之间
            let head = &s[..lparen];
            let tokens = head.split_whitespace().collect::<Vec<_>>();
            if tokens.len() < 3 {
                return Err(PluginError::custom(format!(
                    "CREATE TABLE 结构不完整: {}",
                    s
                )));
            }

            // tokens[0]=CREATE tokens[1]=TABLE tokens[2..]= [IF NOT EXISTS] name
            let mut idx = 2;
            if tokens
                .get(idx)
                .map(|t| t.eq_ignore_ascii_case("IF"))
                .unwrap_or(false)
            {
                idx += 3;
            }

            let table_name = tokens
                .get(idx)
                .ok_or_else(|| PluginError::custom(format!("找不到表名: {}", s)))?
                .trim_matches('"')
                .trim_matches('`')
                .trim_matches('[')
                .trim_matches(']')
                .to_string();

            // 括号内按顶层逗号切列
            let body = &s[lparen + 1..rparen];
            let mut cols = HashSet::new();
            let mut depth = 0i32;
            let mut start = 0usize;
            let bytes = body.as_bytes();

            for i in 0..=bytes.len() {
                let end = i == bytes.len();
                let b = if end { b',' } else { bytes[i] };
                match b {
                    b'(' => depth += 1,
                    b')' => depth -= 1,
                    b',' if depth == 0 => {
                        let seg = body[start..i].trim();
                        start = i + 1;
                        if seg.is_empty() {
                            continue;
                        }

                        // 跳过约束行
                        let first_word = seg.split_whitespace().next().unwrap_or("").to_uppercase();
                        if matches!(
                            first_word.as_str(),
                            "PRIMARY" | "FOREIGN" | "UNIQUE" | "CHECK" | "CONSTRAINT"
                        ) {
                            continue;
                        }

                        let col = seg
                            .split_whitespace()
                            .next()
                            .unwrap_or("")
                            .trim_matches('"')
                            .trim_matches('`')
                            .trim_matches('[')
                            .trim_matches(']')
                            .to_string();

                        if !col.is_empty() {
                            cols.insert(col);
                        }
                    }
                    _ => {}
                }
            }

            if cols.is_empty() {
                return Err(PluginError::custom(format!(
                    "表 {} 没有解析出列",
                    table_name
                )));
            }
            tables.insert(table_name, cols);
        }

        Ok(PluginSchema { tables })
    }

    pub fn is_table_allowed(&self, t: &str) -> bool {
        self.tables.contains_key(t)
    }

    pub fn is_column_allowed(&self, t: &str, c: &str) -> bool {
        self.tables.get(t).map_or(false, |cols| cols.contains(c))
    }

    pub fn table_names(&self) -> impl Iterator<Item = &String> {
        self.tables.keys()
    }
}
