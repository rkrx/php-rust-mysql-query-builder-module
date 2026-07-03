#![allow(clippy::must_use_candidate)]
#![cfg_attr(windows, feature(abi_vectorcall))]

#[cfg(all(feature = "php-extension", not(test)))]
use ext_php_rs::prelude::*;

#[cfg(all(feature = "php-extension", not(test)))]
type NativeResult<T> = ext_php_rs::exception::PhpResult<T>;
#[cfg(not(all(feature = "php-extension", not(test))))]
type NativeResult<T> = Result<T, String>;

const MYSQL_OFFSET_WITHOUT_LIMIT: &str = "18446744073709551615";

#[derive(Clone, Debug)]
struct JoinClause {
    kind: String,
    table: String,
    condition: Option<String>,
}

#[derive(Clone, Debug)]
struct OrderClause {
    expression: String,
    direction: String,
}

#[derive(Clone, Debug)]
struct Assignment {
    field: Option<String>,
    sql: String,
}

impl Assignment {
    fn field(field: String, value_sql: String) -> Self {
        Self {
            field: Some(field),
            sql: value_sql,
        }
    }

    fn raw(sql: String) -> Self {
        Self { field: None, sql }
    }
}

fn quote_field(field: &str) -> String {
    if field.contains('`') {
        return field.to_string();
    }
    format!("`{}`", field.split('.').collect::<Vec<_>>().join("`.`"))
}

fn fixed_direction(direction: String) -> String {
    if direction.to_uppercase() == "ASC" {
        "ASC".to_string()
    } else {
        "DESC".to_string()
    }
}

fn push_tables(query: &mut String, tables: &[String]) {
    if tables.is_empty() {
        return;
    }

    let lines = tables
        .iter()
        .map(|table| format!("\t{table}"))
        .collect::<Vec<_>>();
    query.push_str(&lines.join(",\n"));
    query.push('\n');
}

fn push_joins(query: &mut String, joins: &[JoinClause]) {
    for join in joins {
        query.push_str(&join.kind);
        query.push_str(" JOIN\n\t");
        query.push_str(&join.table);
        if let Some(condition) = &join.condition {
            if !condition.is_empty() {
                query.push_str(" ON ");
                query.push_str(condition);
            }
        }
        query.push('\n');
    }
}

fn push_condition_lines(query: &mut String, token: &str, conditions: &[String]) {
    if conditions.is_empty() {
        return;
    }
    query.push_str(token);
    query.push('\n');
    query.push('\t');
    query.push_str(&conditions.join("\n\tAND\n\t"));
    query.push('\n');
}

fn push_order(query: &mut String, order: &[OrderClause]) {
    if order.is_empty() {
        return;
    }

    query.push_str("ORDER BY\n");
    let lines = order
        .iter()
        .map(|order| format!("\t{} {}", order.expression, order.direction))
        .collect::<Vec<_>>();
    query.push_str(&lines.join(",\n"));
    query.push('\n');
}

fn push_limit_offset(
    query: &mut String,
    limit: &Option<String>,
    offset: &Option<String>,
    offset_requires_limit: bool,
) {
    let effective_limit = if limit.is_none() && offset_requires_limit && offset.is_some() {
        Some(MYSQL_OFFSET_WITHOUT_LIMIT.to_string())
    } else {
        limit.clone()
    };

    if let Some(limit) = effective_limit {
        query.push_str("LIMIT\n\t");
        query.push_str(&limit);
        query.push('\n');
    }

    if let Some(offset) = offset {
        query.push_str("OFFSET\n\t");
        query.push_str(offset);
        query.push('\n');
    }
}

fn assignment_lines(assignments: &[Assignment], mask: &Option<Vec<String>>) -> Vec<String> {
    assignments
        .iter()
        .filter_map(|assignment| match &assignment.field {
            Some(field) => {
                if let Some(mask) = mask {
                    if !mask.iter().any(|name| name == field) {
                        return None;
                    }
                }
                Some(format!("\t{}={}", quote_field(field), assignment.sql))
            }
            None => {
                if mask.is_some() {
                    return None;
                }
                Some(format!("\t{}", assignment.sql))
            }
        })
        .collect()
}

fn wrap_union_query(query: &str) -> String {
    let query = query.trim();
    let query = query.split('\n').collect::<Vec<_>>().join("\n\t");
    format!("(\n\t{query}\n)")
}

#[cfg_attr(all(feature = "php-extension", not(test)), php_class)]
#[cfg_attr(
    all(feature = "php-extension", not(test)),
    php(name = "Kir\\MySQL\\Rust\\NativeSelect")
)]
#[derive(Default, Debug)]
pub struct NativeSelect {
    fields: Vec<(String, Option<String>)>,
    tables: Vec<String>,
    joins: Vec<JoinClause>,
    where_conditions: Vec<String>,
    having_conditions: Vec<String>,
    group_by: Vec<String>,
    order_by: Vec<OrderClause>,
    unions: Vec<(String, String)>,
    limit: Option<String>,
    offset: Option<String>,
    calc_found_rows: bool,
    for_update: bool,
    distinct: bool,
}

#[cfg_attr(all(feature = "php-extension", not(test)), php_impl)]
impl NativeSelect {
    pub fn __construct() -> Self {
        Self::default()
    }

    pub fn set_distinct(&mut self, distinct: bool) {
        self.distinct = distinct;
    }

    pub fn set_for_update(&mut self, enabled: bool) {
        self.for_update = enabled;
    }

    pub fn set_calc_found_rows(&mut self, enabled: bool) {
        self.calc_found_rows = enabled;
    }

    pub fn add_field(&mut self, expression: String, alias: Option<String>) {
        self.fields.push((expression, alias));
    }

    pub fn add_table(&mut self, table: String) {
        self.tables.push(table);
    }

    pub fn add_join(&mut self, kind: String, table: String, condition: Option<String>) {
        self.joins.push(JoinClause {
            kind,
            table,
            condition,
        });
    }

    pub fn add_where(&mut self, condition: String) {
        self.where_conditions.push(condition);
    }

    pub fn add_having(&mut self, condition: String) {
        self.having_conditions.push(condition);
    }

    pub fn add_group_by(&mut self, expression: String) {
        self.group_by.push(expression);
    }

    pub fn add_order_by(&mut self, expression: String, direction: String) {
        self.order_by.push(OrderClause {
            expression,
            direction: fixed_direction(direction),
        });
    }

    pub fn clear_order_by(&mut self) {
        self.order_by.clear();
    }

    pub fn set_limit(&mut self, limit: Option<String>) {
        self.limit = limit;
    }

    pub fn set_offset(&mut self, offset: Option<String>) {
        self.offset = offset;
    }

    pub fn add_union(&mut self, query: String, all: bool) {
        self.unions
            .push((if all { "ALL" } else { "" }.to_string(), query));
    }

    pub fn to_string(&self) -> NativeResult<String> {
        let mut query = "SELECT".to_string();
        if self.calc_found_rows {
            query.push_str(" SQL_CALC_FOUND_ROWS");
        }
        if self.distinct {
            query.push_str(" DISTINCT");
        }
        query.push('\n');

        if self.fields.is_empty() {
            query.push_str("\t*\n");
        } else {
            let lines = self
                .fields
                .iter()
                .map(|(expression, alias)| match alias {
                    Some(alias) => format!("\t{expression} AS `{alias}`"),
                    None => format!("\t{expression}"),
                })
                .collect::<Vec<_>>();
            query.push_str(&lines.join(",\n"));
            query.push('\n');
        }

        if !self.tables.is_empty() {
            query.push_str("FROM\n");
        }
        push_tables(&mut query, &self.tables);
        push_joins(&mut query, &self.joins);
        push_condition_lines(&mut query, "WHERE", &self.where_conditions);

        if !self.group_by.is_empty() {
            query.push_str("GROUP BY\n");
            let lines = self
                .group_by
                .iter()
                .map(|expression| format!("\t{expression}"))
                .collect::<Vec<_>>();
            query.push_str(&lines.join(",\n"));
            query.push('\n');
        }

        push_condition_lines(&mut query, "HAVING", &self.having_conditions);
        push_order(&mut query, &self.order_by);
        push_limit_offset(&mut query, &self.limit, &self.offset, true);

        if !self.unions.is_empty() {
            let mut queries = vec![wrap_union_query(&query)];
            for (modifier, union_query) in &self.unions {
                if modifier == "ALL" {
                    queries.push("UNION ALL".to_string());
                } else {
                    queries.push("UNION".to_string());
                }
                queries.push(wrap_union_query(union_query));
            }
            query = queries.join(" ");
        }

        if self.for_update {
            query.push_str("FOR UPDATE\n");
        }

        Ok(query)
    }
}

#[cfg_attr(all(feature = "php-extension", not(test)), php_class)]
#[cfg_attr(
    all(feature = "php-extension", not(test)),
    php(name = "Kir\\MySQL\\Rust\\NativeInsert")
)]
#[derive(Default, Debug)]
pub struct NativeInsert {
    table: Option<String>,
    fields: Vec<Assignment>,
    update_fields: Vec<Assignment>,
    ignore: bool,
    key_field: Option<String>,
    from_select: Option<(Vec<String>, String)>,
    mask: Option<Vec<String>>,
}

#[cfg_attr(all(feature = "php-extension", not(test)), php_impl)]
impl NativeInsert {
    pub fn __construct() -> Self {
        Self::default()
    }

    pub fn set_table(&mut self, table: String) {
        self.table = Some(table);
    }

    pub fn set_ignore(&mut self, ignore: bool) {
        self.ignore = ignore;
    }

    pub fn set_key_field(&mut self, field: Option<String>) {
        self.key_field = field;
    }

    pub fn set_mask(&mut self, mask: Option<Vec<String>>) {
        self.mask = mask;
    }

    pub fn add_field(&mut self, field: String, value_sql: String) {
        self.fields.push(Assignment::field(field, value_sql));
    }

    pub fn add_raw_field(&mut self, sql: String) {
        self.fields.push(Assignment::raw(sql));
    }

    pub fn add_update_field(&mut self, field: String, value_sql: String) {
        self.update_fields.push(Assignment::field(field, value_sql));
    }

    pub fn add_raw_update_field(&mut self, sql: String) {
        self.update_fields.push(Assignment::raw(sql));
    }

    pub fn set_from_select(&mut self, fields: Vec<String>, select_sql: String) {
        self.from_select = Some((fields, select_sql));
    }

    pub fn to_string(&self) -> NativeResult<String> {
        let table = self
            .table
            .as_ref()
            .ok_or_else(|| "Specify a table-name".to_string())?;

        let mut parts = Vec::new();
        let ignore = if self.ignore { " IGNORE" } else { "" };
        parts.push(format!("INSERT{ignore} INTO\n\t{table}\n"));

        if let Some((fields, select_sql)) = &self.from_select {
            parts.push(format!("\t({})\n", fields.join(", ")));
            parts.push(select_sql.to_string());
        } else {
            let insert_data = assignment_lines(&self.fields, &self.mask);
            if insert_data.is_empty() {
                return Err("No field-data found".into());
            }
            parts.push(format!("SET\n{}\n", insert_data.join(",\n")));
        }

        let mut update_data = Vec::new();
        if !self.update_fields.is_empty() {
            if let Some(key_field) = &self.key_field {
                update_data.push(format!("\t`{key_field}` = LAST_INSERT_ID({key_field})"));
            }
            update_data.extend(assignment_lines(&self.update_fields, &self.mask));
        }

        if !update_data.is_empty() {
            parts.push(format!(
                "ON DUPLICATE KEY UPDATE\n{}\n",
                update_data.join(",\n")
            ));
        }

        Ok(parts.join(""))
    }
}

#[cfg_attr(all(feature = "php-extension", not(test)), php_class)]
#[cfg_attr(
    all(feature = "php-extension", not(test)),
    php(name = "Kir\\MySQL\\Rust\\NativeUpdate")
)]
#[derive(Default, Debug)]
pub struct NativeUpdate {
    tables: Vec<String>,
    joins: Vec<JoinClause>,
    assignments: Vec<Assignment>,
    where_conditions: Vec<String>,
    order_by: Vec<OrderClause>,
    limit: Option<String>,
    offset: Option<String>,
    mask: Option<Vec<String>>,
}

#[cfg_attr(all(feature = "php-extension", not(test)), php_impl)]
impl NativeUpdate {
    pub fn __construct() -> Self {
        Self::default()
    }

    pub fn add_table(&mut self, table: String) {
        self.tables.push(table);
    }

    pub fn add_join(&mut self, kind: String, table: String, condition: Option<String>) {
        self.joins.push(JoinClause {
            kind,
            table,
            condition,
        });
    }

    pub fn set_mask(&mut self, mask: Option<Vec<String>>) {
        self.mask = mask;
    }

    pub fn add_assignment(&mut self, field: String, value_sql: String) {
        self.assignments.push(Assignment::field(field, value_sql));
    }

    pub fn add_raw_assignment(&mut self, sql: String) {
        self.assignments.push(Assignment::raw(sql));
    }

    pub fn add_where(&mut self, condition: String) {
        self.where_conditions.push(condition);
    }

    pub fn add_order_by(&mut self, expression: String, direction: String) {
        self.order_by.push(OrderClause {
            expression,
            direction: fixed_direction(direction),
        });
    }

    pub fn set_limit(&mut self, limit: Option<String>) {
        self.limit = limit;
    }

    pub fn set_offset(&mut self, offset: Option<String>) {
        self.offset = offset;
    }

    pub fn to_string(&self) -> NativeResult<String> {
        let assignments = assignment_lines(&self.assignments, &self.mask);
        if assignments.is_empty() {
            return Err("No field-data found".into());
        }

        let mut query = "UPDATE\n".to_string();
        push_tables(&mut query, &self.tables);
        push_joins(&mut query, &self.joins);
        query.push_str("SET\n");
        query.push_str(&assignments.join(",\n"));
        query.push('\n');
        push_condition_lines(&mut query, "WHERE", &self.where_conditions);
        push_order(&mut query, &self.order_by);
        push_limit_offset(&mut query, &self.limit, &self.offset, false);

        Ok(query)
    }
}

#[cfg_attr(all(feature = "php-extension", not(test)), php_class)]
#[cfg_attr(
    all(feature = "php-extension", not(test)),
    php(name = "Kir\\MySQL\\Rust\\NativeDelete")
)]
#[derive(Default, Debug)]
pub struct NativeDelete {
    aliases: Vec<String>,
    tables: Vec<String>,
    joins: Vec<JoinClause>,
    where_conditions: Vec<String>,
    order_by: Vec<OrderClause>,
    limit: Option<String>,
    offset: Option<String>,
}

#[cfg_attr(all(feature = "php-extension", not(test)), php_impl)]
impl NativeDelete {
    pub fn __construct() -> Self {
        Self::default()
    }

    pub fn add_table(&mut self, table: String, alias: Option<String>) {
        if let Some(alias) = alias {
            self.aliases.push(alias);
        }
        self.tables.push(table);
    }

    pub fn add_join(&mut self, kind: String, table: String, condition: Option<String>) {
        self.joins.push(JoinClause {
            kind,
            table,
            condition,
        });
    }

    pub fn add_where(&mut self, condition: String) {
        self.where_conditions.push(condition);
    }

    pub fn add_order_by(&mut self, expression: String, direction: String) {
        self.order_by.push(OrderClause {
            expression,
            direction: fixed_direction(direction),
        });
    }

    pub fn set_limit(&mut self, limit: Option<String>) {
        self.limit = limit;
    }

    pub fn set_offset(&mut self, offset: Option<String>) {
        self.offset = offset;
    }

    pub fn to_string(&self) -> NativeResult<String> {
        let mut query = "DELETE ".to_string();
        query.push_str(&self.aliases.join(", "));
        query = query.trim().to_string();
        query.push_str(" FROM\n");
        push_tables(&mut query, &self.tables);
        push_joins(&mut query, &self.joins);
        push_condition_lines(&mut query, "WHERE", &self.where_conditions);
        push_order(&mut query, &self.order_by);
        push_limit_offset(&mut query, &self.limit, &self.offset, false);

        Ok(query)
    }
}

#[cfg(all(feature = "php-extension", not(test)))]
#[php_module]
pub fn get_module(module: ModuleBuilder) -> ModuleBuilder {
    module
        .class::<NativeSelect>()
        .class::<NativeInsert>()
        .class::<NativeUpdate>()
        .class::<NativeDelete>()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn select_renders_basic_query() {
        let mut select = NativeSelect::default();
        select.add_field("a".to_string(), None);
        select.add_table("test t".to_string());
        select.add_where("(a < 1000)".to_string());

        assert_eq!(
            select.to_string().unwrap(),
            "SELECT\n\ta\nFROM\n\ttest t\nWHERE\n\t(a < 1000)\n"
        );
    }

    #[test]
    fn select_renders_offset_without_limit_like_mysql_php_builder() {
        let mut select = NativeSelect::default();
        select.add_field("a".to_string(), None);
        select.add_table("test t".to_string());
        select.set_offset(Some("50".to_string()));

        assert_eq!(
            select.to_string().unwrap(),
            "SELECT\n\ta\nFROM\n\ttest t\nLIMIT\n\t18446744073709551615\nOFFSET\n\t50\n"
        );
    }

    #[test]
    fn insert_renders_duplicate_key_update() {
        let mut insert = NativeInsert::default();
        insert.set_table("travis_test.test1".to_string());
        insert.add_field("field1".to_string(), "123".to_string());
        insert.add_update_field("field2".to_string(), "456".to_string());

        assert_eq!(
            insert.to_string().unwrap(),
            "INSERT INTO\n\ttravis_test.test1\nSET\n\t`field1`=123\nON DUPLICATE KEY UPDATE\n\t`field2`=456\n"
        );
    }

    #[test]
    fn update_renders_join_query() {
        let mut update = NativeUpdate::default();
        update.add_table("travis_test.test1 t1".to_string());
        update.add_join(
            "INNER".to_string(),
            "travis_test.test2 t2".to_string(),
            Some("t1.field1 = t2.field1".to_string()),
        );
        update.add_assignment("t1.field1".to_string(), "1".to_string());

        assert_eq!(
            update.to_string().unwrap(),
            "UPDATE\n\ttravis_test.test1 t1\nINNER JOIN\n\ttravis_test.test2 t2 ON t1.field1 = t2.field1\nSET\n\t`t1`.`field1`=1\n"
        );
    }

    #[test]
    fn delete_renders_multi_table_delete() {
        let mut delete = NativeDelete::default();
        delete.add_table("travis_test.test1 t1".to_string(), Some("t1".to_string()));
        delete.add_table("travis_test.test2 t2".to_string(), Some("t2".to_string()));
        delete.add_where("(t1.a = 1)".to_string());

        assert_eq!(
            delete.to_string().unwrap(),
            "DELETE t1, t2 FROM\n\ttravis_test.test1 t1,\n\ttravis_test.test2 t2\nWHERE\n\t(t1.a = 1)\n"
        );
    }
}
