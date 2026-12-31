//! O texto dos comandos: os parâmetros por nome (`:codigo`) no jeito de cada banco, e o comando sem
//! os valores, para as medidas.

use aylis_core::providers::{DbDialect, DbError, DbErrorKind, DbPlaceholder, DbValue};

/// O maior comando guardado nas medidas, em caracteres.
const SHAPE: usize = 2000;

/// Um pedaço do comando.
#[derive(Debug, PartialEq)]
enum Piece<'a> {
    /// Palavras, sinais e espaços.
    Code(&'a str),
    /// Um texto entre aspas simples (ou `$$`).
    Text(&'a str),
    /// Um nome entre aspas.
    Name(&'a str),
    Comment(&'a str),
    /// `:nome`
    Param(&'a str),
    /// Um `?` solto.
    Question,
}

/// Separa o comando em pedaços, sem confundir o que está em textos, nomes e comentários.
struct Pieces<'a> {
    sql: &'a str,
    at: usize,
    dialect: &'a DbDialect,
}

fn word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b >= 0x80
}

impl<'a> Pieces<'a> {
    /// O fim de um trecho que vai até `end`, que dobrado (`''`) não fecha.
    fn quoted(&self, from: usize, end: u8, escapes: bool) -> usize {
        let b = self.sql.as_bytes();
        let mut i = from;
        while i < b.len() {
            if escapes && b[i] == b'\\' {
                i += 2;
            } else if b[i] == end {
                if b.get(i + 1) != Some(&end) {
                    return i + 1;
                }
                i += 2;
            } else {
                i += 1;
            }
        }
        b.len()
    }

    /// Um pedaço especial que começa em `i`, com o fim dele.
    fn special(&self, i: usize) -> Option<(Piece<'a>, usize)> {
        let (b, name) = (self.sql.as_bytes(), self.dialect.name);
        let cut = |end: usize| &self.sql[i..end.min(b.len())];
        let next = b.get(i + 1).copied().unwrap_or(0);
        let line = || b[i..].iter().position(|c| *c == b'\n').map_or(b.len(), |n| i + n);
        Some(match b[i] {
            // O `q'{...}'` do Oracle e do Firebird: o texto vai até o sinal que o abriu.
            b'\'' if matches!(name, "oracle" | "firebird") && i > 0 && matches!(b[i - 1], b'q' | b'Q') && (i < 2 || !word(b[i - 2]) || (matches!(b[i - 2], b'n' | b'N') && (i < 3 || !word(b[i - 3])))) => {
                let open = self.sql[i + 1..].chars().next()?;
                let close = match open {
                    '(' => ')',
                    '[' => ']',
                    '{' => '}',
                    '<' => '>',
                    c => c,
                };
                let from = i + 1 + open.len_utf8();
                let end = self.sql[from..].find(&format!("{close}'")).map_or(b.len(), |n| from + n + close.len_utf8() + 1);
                (Piece::Text(cut(end)), end)
            }
            b'\'' => {
                // O `E'...'` do PostgreSQL aceita a barra.
                let escaped = name == "postgres" && i > 0 && matches!(b[i - 1], b'e' | b'E') && (i < 2 || !word(b[i - 2]));
                let end = self.quoted(i + 1, b'\'', self.dialect.backslash_escapes || escaped);
                (Piece::Text(cut(end)), end)
            }
            // No MySQL, as aspas duplas também são texto.
            b'"' => {
                let end = self.quoted(i + 1, b'"', self.dialect.backslash_escapes);
                (if name == "mysql" { Piece::Text(cut(end)) } else { Piece::Name(cut(end)) }, end)
            }
            b'`' if name == "mysql" || name == "sqlite" => {
                let end = self.quoted(i + 1, b'`', false);
                (Piece::Name(cut(end)), end)
            }
            b'[' if name == "sqlserver" || name == "sqlite" => {
                let end = self.quoted(i + 1, b']', false);
                (Piece::Name(cut(end)), end)
            }
            b'-' if next == b'-' => (Piece::Comment(cut(line())), line()),
            b'#' if name == "mysql" => (Piece::Comment(cut(line())), line()),
            b'/' if next == b'*' => {
                // Só no PostgreSQL e no SQL Server um comentário tem outro dentro.
                let (mut depth, mut end) = (1, i + 2);
                while end < b.len() && depth > 0 {
                    match (&b[end], b.get(end + 1)) {
                        (b'*', Some(b'/')) => (depth, end) = (depth - 1, end + 2),
                        (b'/', Some(b'*')) if matches!(name, "postgres" | "sqlserver") => (depth, end) = (depth + 1, end + 2),
                        _ => end += 1,
                    }
                }
                (Piece::Comment(cut(end)), end)
            }
            b'$' if name == "postgres" && (i == 0 || !word(b[i - 1])) => {
                let tag = b[i + 1..].iter().position(|c| *c == b'$').map(|n| i + n + 2)?;
                let mark = &self.sql[i..tag];
                if !mark[1..mark.len() - 1].bytes().all(word) || next.is_ascii_digit() {
                    return None;
                }
                let end = self.sql[tag..].find(mark).map_or(b.len(), |n| tag + n + mark.len());
                (Piece::Text(cut(end)), end)
            }
            b':' if next.is_ascii_alphabetic() || next == b'_' => {
                // O `::tipo` do PostgreSQL não é parâmetro.
                if i > 0 && b[i - 1] == b':' {
                    return None;
                }
                let end = i + 1 + b[i + 1..].iter().position(|c| !(c.is_ascii_alphanumeric() || *c == b'_')).unwrap_or(b.len() - i - 1);
                (Piece::Param(&self.sql[i + 1..end]), end)
            }
            b'?' => (Piece::Question, i + 1),
            _ => return None,
        })
    }
}

impl<'a> Iterator for Pieces<'a> {
    type Item = Piece<'a>;

    fn next(&mut self) -> Option<Piece<'a>> {
        let start = self.at;
        for i in start..self.sql.len() {
            if !self.sql.is_char_boundary(i) {
                continue;
            }
            if let Some((piece, end)) = self.special(i) {
                if i > start {
                    self.at = i;
                    return Some(Piece::Code(&self.sql[start..i]));
                }
                self.at = end.min(self.sql.len());
                return Some(piece);
            }
        }
        self.at = self.sql.len();
        (start < self.sql.len()).then(|| Piece::Code(&self.sql[start..]))
    }
}

fn pieces<'a>(sql: &'a str, dialect: &'a DbDialect) -> Pieces<'a> {
    Pieces { sql, at: 0, dialect }
}

/// O comando com os parâmetros no jeito do banco, e os valores na ordem.
#[cfg(test)]
pub(crate) fn bind(sql: &str, params: &[(&str, DbValue)], dialect: &DbDialect) -> Result<(String, Vec<DbValue>), DbError> {
    bind_with(sql, params, dialect, false)
}

/// O [`bind`] com o texto como `varchar` (`varchar`, só no estilo `@P1` do SQL Server): cada
/// parâmetro de texto vai como `CAST(@P1 AS VARCHAR(8000))` (o `VARCHAR(MAX)` no texto de mais de 8000
/// bytes em UTF-8, que nunca é menor que na página de código do banco).
pub(crate) fn bind_with(sql: &str, params: &[(&str, DbValue)], dialect: &DbDialect, varchar: bool) -> Result<(String, Vec<DbValue>), DbError> {
    let wrong = |m: String| DbError::new(DbErrorKind::Other, m);
    let mut text = String::with_capacity(sql.len() + 16);
    let mut values: Vec<DbValue> = Vec::new();
    // O lugar de cada parâmetro já escrito: o mesmo nome duas vezes é o mesmo `$1`.
    let mut places: Vec<(&str, Vec<usize>)> = Vec::new();
    for piece in pieces(sql, dialect) {
        let name = match piece {
            Piece::Code(s) | Piece::Text(s) | Piece::Name(s) | Piece::Comment(s) => {
                text.push_str(s);
                continue;
            }
            Piece::Question if dialect.placeholder == DbPlaceholder::Question => return Err(wrong("use um parâmetro com nome (:codigo) no lugar do ?".into())),
            Piece::Question => {
                text.push('?');
                continue;
            }
            Piece::Param(name) => name,
        };
        let (_, value) = params.iter().find(|(n, _)| *n == name).ok_or_else(|| wrong(format!("falta o valor do parâmetro :{name}")))?;
        let known = places.iter().position(|(n, _)| *n == name);
        if known.is_none() {
            places.push((name, Vec::new()));
        }
        let at = known.unwrap_or(places.len() - 1);
        let one = std::slice::from_ref(value);
        let items = if let DbValue::List(items) = value { items.as_slice() } else { one };
        if items.is_empty() {
            // Uma lista vazia não encontra nada.
            text.push_str("null");
        }
        // Os nulos escritos no texto não ocupam lugar.
        let mut used = 0;
        for (i, item) in items.iter().enumerate() {
            if i > 0 {
                text.push_str(", ");
            }
            if matches!(item, DbValue::List(_)) {
                return Err(wrong(format!("o parâmetro :{name} é uma lista dentro de outra")));
            }
            if dialect.null_in_text && *item == DbValue::Null {
                text.push_str("null");
                continue;
            }
            match dialect.placeholder {
                DbPlaceholder::Question => {
                    values.push(item.clone());
                    text.push('?');
                }
                style => {
                    let n = match places[at].1.get(used) {
                        Some(n) if known.is_some() => *n,
                        _ => {
                            values.push(item.clone());
                            places[at].1.push(values.len());
                            values.len()
                        }
                    };
                    used += 1;
                    let cast = match &values[n - 1] {
                        DbValue::Text(s) if varchar && style == DbPlaceholder::AtP => Some(if s.len() > 8000 { "MAX" } else { "8000" }),
                        _ => None,
                    };
                    if cast.is_some() {
                        text.push_str("CAST(");
                    }
                    text.push_str(match style {
                        DbPlaceholder::Dollar => "$",
                        DbPlaceholder::Named => ":p",
                        _ => "@P",
                    });
                    text.push_str(&n.to_string());
                    if let Some(size) = cast {
                        text.push_str(" AS VARCHAR(");
                        text.push_str(size);
                        text.push_str("))");
                    }
                }
            }
        }
    }
    // Um nome trocado não passa em silêncio.
    if let Some((name, _)) = params.iter().find(|(n, _)| !places.iter().any(|(p, _)| p == n)) {
        return Err(wrong(format!("o comando não tem o parâmetro :{name}")));
    }
    Ok((text, values))
}

/// O comando sem comentários, com os espaços juntos e os valores escritos nele trocados por `?`: o
/// nome dele nas medidas. Nenhum dado de ninguém vai para o log.
pub(crate) fn shape(sql: &str, dialect: &DbDialect) -> String {
    let mut out = String::with_capacity(sql.len());
    let space = |out: &mut String| {
        if !out.is_empty() && !out.ends_with(' ') {
            out.push(' ');
        }
    };
    for piece in pieces(sql, dialect) {
        match piece {
            Piece::Comment(_) => space(&mut out),
            Piece::Text(_) | Piece::Question => out.push('?'),
            Piece::Name(s) => out.push_str(s),
            Piece::Param(s) => {
                out.push(':');
                out.push_str(s);
            }
            Piece::Code(s) => {
                let mut chars = s.chars().peekable();
                while let Some(c) = chars.next() {
                    let after_word = out.chars().next_back().is_some_and(|p| p.is_alphanumeric() || p == '_' || p == '$');
                    if c.is_whitespace() {
                        space(&mut out);
                    } else if c.is_ascii_digit() && !after_word {
                        while chars.peek().is_some_and(|n| n.is_ascii_alphanumeric() || *n == '.') {
                            chars.next();
                        }
                        out.push('?');
                    } else {
                        out.push(c);
                    }
                }
            }
        }
        if out.len() > SHAPE {
            out.truncate(out.char_indices().map(|(i, _)| i).take_while(|i| *i <= SHAPE).last().unwrap_or(0));
            out.push('…');
            break;
        }
    }
    out.trim().trim_end_matches(';').trim_end().to_string()
}

/// O comando mexe na transação por conta própria (`begin`, `commit`): o controle é do
/// [`Db::transaction`](crate::Db::transaction).
pub(crate) fn changes_transaction(sql: &str, dialect: &DbDialect) -> bool {
    let code: String = pieces(sql, dialect).filter_map(|p| if let Piece::Code(s) = p { Some(s) } else { None }).take(2).collect::<Vec<_>>().join(" ").to_ascii_lowercase();
    let mut words = code.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').filter(|w| !w.is_empty());
    match (words.next().unwrap_or_default(), words.next().unwrap_or_default()) {
        // No SQL Server e no Oracle, o `begin` sozinho abre um bloco.
        ("begin", next) => !matches!(dialect.name, "sqlserver" | "oracle") || next.starts_with("tran"),
        ("commit" | "rollback" | "savepoint", _) => true,
        ("start", "transaction") | ("set", "transaction") | ("save", "transaction" | "tran") | ("release", "savepoint") => true,
        _ => false,
    }
}

/// O comando pode trocar o que está gravado na conexão: ela é limpa antes de voltar ao pool.
pub(crate) fn changes_session(sql: &str) -> bool {
    let text = sql.to_ascii_lowercase();
    let first = text.split_whitespace().next().unwrap_or_default();
    let calls = ["set_config", "set_session_context", "rdb$set_context", "alter session", "dbms_session", "dbms_application_info", "aylis_session.set_value", ":="];
    matches!(first, "set" | "reset" | "discard") || calls.iter().any(|c| text.contains(c))
}

/// O nome de uma coluna como o app a escreveu: o Firebird e o Oracle guardam em maiúsculas o nome sem
/// aspas, e ele volta em minúsculas, como nos outros bancos.
#[allow(dead_code)]
pub(crate) fn column_name(name: &str) -> String {
    if name.chars().any(char::is_lowercase) { name.to_string() } else { name.to_lowercase() }
}

/// Os comandos de um script do Firebird ou do Oracle, que só recebem um por vez. O `;` separa, menos
/// dentro do corpo de uma trigger, procedure, função ou pacote; o `SET TERM` do Firebird e a `/` sozinha
/// na linha do Oracle também valem, como nas ferramentas de cada um.
#[allow(dead_code)]
pub(crate) fn statements(sql: &str, dialect: &DbDialect) -> Vec<String> {
    let oracle = dialect.name == "oracle";
    let slash = |at: usize| {
        let line = |t: &str| t.trim_matches([' ', '\t', '\r']).is_empty();
        line(sql[..at].rsplit('\n').next().unwrap_or_default()) && line(sql[at + 1..].split('\n').next().unwrap_or_default())
    };
    let codes: Vec<(usize, &str)> = pieces(sql, dialect).filter_map(|p| if let Piece::Code(s) = p { Some((s.as_ptr() as usize - sql.as_ptr() as usize, s)) } else { None }).collect();
    let slashes = oracle && codes.iter().any(|(at, s)| s.match_indices('/').any(|(i, _)| slash(at + i)));
    let mut list = Vec::new();
    let mut term = ";".to_string();
    let (mut start, mut now) = (0, Body::default());
    for (at, code) in codes {
        let b = code.as_bytes();
        let mut i = 0;
        while i < b.len() {
            if word(b[i]) || b[i] == b'$' {
                let end = i + b[i..].iter().position(|c| !(word(*c) || *c == b'$')).unwrap_or(b.len() - i);
                // O `^` ou o `!!` do `SET TERM` nunca é uma palavra.
                now.word(&code[i..end].to_ascii_lowercase(), oracle);
                i = end;
                continue;
            }
            let here = at + i;
            let line = oracle && b[i] == b'/' && slash(here);
            let ends = line || (code[i..].starts_with(&term) && (term != ";" || (now.can_end() && !(slashes && now.inside))));
            if !ends {
                now.after_end &= b[i].is_ascii_whitespace();
                i += code[i..].chars().next().map_or(1, char::len_utf8);
                continue;
            }
            let size = if line { 1 } else { term.len() };
            // O bloco do Oracle termina com o `;` dele.
            let text = sql[start..if oracle && now.inside && !line { here + size } else { here }].trim();
            if now.words.first().is_some_and(|w| w == "set") && now.words.get(1).is_some_and(|w| w == "term") && !oracle {
                if let Some(t) = text.split_whitespace().last() {
                    term = t.to_string();
                }
            } else if !now.words.is_empty() {
                list.push(text.to_string());
            }
            (start, now) = (here + size, Body::default());
            i += size;
        }
    }
    if !now.words.is_empty() {
        list.push(sql[start..].trim().to_string());
    }
    list
}

/// Onde está a leitura de um comando do script.
#[derive(Default)]
struct Body {
    /// As primeiras palavras.
    words: Vec<String>,
    /// Dentro do corpo de uma trigger, procedure, função ou pacote.
    inside: bool,
    opened: bool,
    depth: i32,
    /// Acabou de passar por um `end`.
    after_end: bool,
}

impl Body {
    fn can_end(&self) -> bool {
        !self.inside || (self.opened && self.depth <= 0)
    }

    /// `trigger`, `package`...: o que tem corpo com `;` dentro.
    fn kind(&self) -> Option<&str> {
        let w: Vec<&str> = self.words.iter().map(String::as_str).collect();
        match w.as_slice() {
            ["begin" | "declare", ..] => Some("block"),
            ["execute", "block", ..] => Some("block"),
            ["create" | "recreate" | "alter", rest @ ..] => rest.iter().enumerate().find_map(|(i, x)| match *x {
                "trigger" | "procedure" | "function" | "package" => Some(*x),
                "type" if rest.get(i + 1) == Some(&"body") => Some("package"),
                _ => None,
            }),
            _ => None,
        }
    }

    fn word(&mut self, word: &str, oracle: bool) {
        let after_end = std::mem::take(&mut self.after_end);
        if self.words.len() < 6 {
            self.words.push(word.to_string());
        }
        let kind = self.kind().unwrap_or_default().to_string();
        if kind.is_empty() {
            return;
        }
        match word {
            "external" | "language" if !self.opened => self.inside = false,
            "as" | "is" | "declare" | "begin" | "compound" if !self.inside => {
                // O pacote e a trigger composta do Oracle abrem sem `begin`.
                self.inside = true;
                if oracle && ((kind == "package" && word != "begin") || word == "compound") {
                    (self.depth, self.opened) = (1, true);
                }
            }
            _ => {}
        }
        match word {
            "begin" => (self.depth, self.opened) = (self.depth + 1, true),
            "case" if !(oracle && after_end) => self.depth += 1,
            // O `end if` e o `end loop` do Oracle fecham o que não foi contado.
            "if" | "loop" if oracle && after_end => self.depth += 1,
            "end" => (self.depth, self.after_end) = (self.depth - 1, true),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub const PG: DbDialect = DbDialect { name: "postgres", placeholder: DbPlaceholder::Dollar, null_in_text: false, backslash_escapes: false, error_ends_transaction: true };
    pub const MY: DbDialect = DbDialect { name: "mysql", placeholder: DbPlaceholder::Question, null_in_text: false, backslash_escapes: true, error_ends_transaction: false };
    pub const MS: DbDialect = DbDialect { name: "sqlserver", placeholder: DbPlaceholder::AtP, null_in_text: true, backslash_escapes: false, error_ends_transaction: false };

    pub const FB: DbDialect = DbDialect { name: "firebird", placeholder: DbPlaceholder::Question, null_in_text: false, backslash_escapes: false, error_ends_transaction: false };
    pub const OR: DbDialect = DbDialect { name: "oracle", placeholder: DbPlaceholder::Named, null_in_text: false, backslash_escapes: false, error_ends_transaction: false };

    fn text(sql: &str, names: &[&str], d: &DbDialect) -> String {
        let params: Vec<_> = names.iter().enumerate().map(|(i, n)| (*n, DbValue::Int(i as i64))).collect();
        bind(sql, &params, d).unwrap_or_else(|e| panic!("{sql}: {e}")).0
    }

    #[test]
    fn names_become_the_mark_of_each_bank() {
        let sql = "select * from t where a = :a and b > :b or a <> :a";
        assert_eq!(text(sql, &["a", "b"], &PG), "select * from t where a = $1 and b > $2 or a <> $1");
        assert_eq!(text(sql, &["a", "b"], &MS), "select * from t where a = @P1 and b > @P2 or a <> @P1");
        assert_eq!(text(sql, &["a", "b"], &OR), "select * from t where a = :p1 and b > :p2 or a <> :p1");
        assert_eq!(text(sql, &["a", "b"], &FB), "select * from t where a = ? and b > ? or a <> ?");
        let (sql, values) = bind(sql, &[("b", DbValue::Int(2)), ("a", DbValue::Int(1))], &MY).unwrap();
        assert_eq!((sql.as_str(), values), ("select * from t where a = ? and b > ? or a <> ?", vec![DbValue::Int(1), DbValue::Int(2), DbValue::Int(1)]));
    }

    #[test]
    fn what_only_looks_like_a_parameter() {
        for sql in [
            "select ':a', 'it''s :a'",
            "select \"col:a\" from t -- :a\n",
            "/* :a /* :b */ :c */ select 1",
            "select x::text, y::int4 from t",
            "select $$ :a $$, $f$ ':a' $$ $f$",
            "select E'\\':a', 1",
            "select '10:30'::time",
            "select data->>'x:y' from t where d ? 'k'",
            "select 'ação :a'",
        ] {
            assert_eq!(text(sql, &[], &PG), sql);
        }
        for sql in ["select '\\':a'", "select \":a\"", "select `c:a`", "select 1 # :a\n", "set @x := 1", "/* /* :a */ select 1"] {
            assert_eq!(text(sql, &[], &MY), sql);
        }
        for d in [&FB, &OR] {
            for sql in ["select q'{it's :a}', nq'[:a]', q'!:a!' from t", "/* /* :a */ select 1", "select \":a\", 'q', ':a'"] {
                assert_eq!(text(sql, &[], d), sql);
            }
        }
        assert_eq!(text("select [c:a], '\\', :b", &["b"], &MS), "select [c:a], '\\', @P1");
        assert_eq!(text("select :a::bigint, e':b'", &["a"], &PG), "select $1::bigint, e':b'");
        assert_eq!(text("select :ação", &["a"], &PG), "select $1ção", "o nome vai até a primeira letra com acento");
    }

    #[test]
    fn a_text_that_never_closes() {
        for d in [&PG, &MY, &MS, &FB, &OR] {
            for sql in ["'", "select 'abc", "select 'abc\\", "\"", "/*", "/* /*", "--", "$", "$$", "$a$ x", "[", "`", ":", "::", "?x", "select 'á", "é'"] {
                let _ = bind(sql, &[], d);
                let _ = shape(sql, d);
                let _ = changes_transaction(sql, d);
            }
        }
    }

    #[test]
    fn a_list_opens_and_an_empty_one_finds_nothing() {
        let list = |n: &[i64]| DbValue::List(n.iter().map(|i| DbValue::Int(*i)).collect());
        let sql = "select * from t where id in (:ids) and x = :x and not id in (:ids)";
        let (pg, values) = bind(sql, &[("ids", list(&[7, 8])), ("x", DbValue::Int(1))], &PG).unwrap();
        assert_eq!((pg.as_str(), values.len()), ("select * from t where id in ($1, $2) and x = $3 and not id in ($1, $2)", 3));
        let (my, values) = bind(sql, &[("ids", list(&[7, 8])), ("x", DbValue::Int(1))], &MY).unwrap();
        assert_eq!((my.matches('?').count(), values.len()), (5, 5));
        assert_eq!(bind("in (:ids)", &[("ids", list(&[]))], &PG).unwrap().0, "in (null)");
        assert!(bind(":a", &[("a", DbValue::List(vec![list(&[1])]))], &PG).is_err());
    }

    #[test]
    fn nulls_where_the_bank_needs_the_text() {
        let params = [("a", DbValue::Null), ("b", DbValue::Int(1))];
        let sql = "values (:a, :b, :a)";
        assert_eq!(bind(sql, &params, &MS).unwrap(), ("values (null, @P1, null)".into(), vec![DbValue::Int(1)]));
        assert_eq!(bind(sql, &params, &PG).unwrap(), ("values ($1, $2, $1)".into(), vec![DbValue::Null, DbValue::Int(1)]));
        let mixed = DbValue::List(vec![DbValue::Int(1), DbValue::Null, DbValue::Int(2)]);
        assert_eq!(bind("(:a) (:a)", &[("a", mixed)], &MS).unwrap().0, "(@P1, null, @P2) (@P1, null, @P2)");
    }

    #[test]
    fn wrong_names_are_told() {
        let of = |sql, params: &[(&str, DbValue)], d| bind(sql, params, d).unwrap_err().message;
        assert!(of("select :a", &[], &PG).contains(":a"));
        assert!(of("select 1", &[("b", DbValue::Null)], &PG).contains(":b"));
        assert!(of("select ?", &[], &MY).contains(":codigo"));
    }

    #[test]
    fn the_shape_hides_the_values() {
        for (sql, expected) in [
            ("select  *\n\tfrom t -- nota\n where a = 'João' and b=10.5", "select * from t where a = ? and b=?"),
            ("select a1, t2.x from t2 where id = :id;", "select a1, t2.x from t2 where id = :id"),
            ("/* x */ update t set v = v + 1 where id in (1,2, 3)", "update t set v = v + ? where id in (?,?, ?)"),
            ("select 0xFF, 1e5", "select ?, ?"),
        ] {
            assert_eq!(shape(sql, &PG), expected);
        }
        assert!(shape(&format!("select {}", "é,".repeat(5000)), &PG).chars().count() <= SHAPE + 2);
    }

    #[test]
    fn who_controls_the_transaction() {
        for sql in ["begin", " BEGIN;", "-- x\ncommit", "ROLLBACK to savepoint a", "start transaction", "set transaction isolation level serializable", "savepoint x"] {
            assert!(changes_transaction(sql, &PG), "{sql}");
        }
        for sql in ["select 1", "update commits set a = 1", "set x = 1", "select 'begin'", ""] {
            assert!(!changes_transaction(sql, &PG), "{sql}");
        }
        assert!(!changes_transaction("begin select 1 end", &MS));
        assert!(!changes_transaction("begin p_x(1); end;", &OR) && changes_transaction("begin transaction", &OR));
        assert!(changes_transaction("begin tran", &MS) && changes_transaction("save transaction x", &MS));
    }

    #[test]
    fn the_statements_of_a_script() {
        for d in [&FB, &OR] {
            assert_eq!(statements("create table a (x int);\n-- nota; x\ninsert into a values (';');\n;;\n/* fim; */", d), ["create table a (x int)", "-- nota; x\ninsert into a values (';')"], "{}", d.name);
            assert_eq!(statements("select 1 from t", d), ["select 1 from t"]);
            assert!(statements(" ; -- nada\n", d).is_empty());
        }
        let trigger = "create trigger t for a before insert as declare variable x int; begin if (new.x < 0) then begin x = case when 1 = 1 then 2 end; exception e; end if (x = 1) then x = 2; end";
        assert_eq!(statements(&format!("{trigger};\ninsert into a values (1); commit"), &FB), [trigger, "insert into a values (1)", "commit"]);
        assert_eq!(statements("set term ^ ;\ncreate procedure p as begin x = 1; end^\nset term ; ^\nselect 1 from a; alter trigger t inactive; select 2 from a", &FB), ["create procedure p as begin x = 1; end", "select 1 from a", "alter trigger t inactive", "select 2 from a"]);
        assert_eq!(statements("create function f (x int) returns int external name 'm!f' engine udr; select 1 from a", &FB).len(), 2);

        let trigger = "create or replace trigger t before insert on a referencing new as n for each row declare y int; begin if :n.x < 0 then y := case when 1 = 1 then 2 end; end if; for i in 1..2 loop null; end loop; end;";
        assert_eq!(statements(&format!("{trigger}\ninsert into a values (1); begin p; end;"), &OR), [trigger, "insert into a values (1)", "begin p; end;"]);
        let package = "create or replace package body p as v int; procedure a is begin null; end; function b return int is begin return 1; end b; end p;";
        assert_eq!(statements(&format!("{package} select 1 from a;"), &OR), [package, "select 1 from a"]);
        // Com a barra, o bloco vai até ela, como no SQL*Plus.
        let block = "declare procedure q is begin null; end; begin q; end;";
        assert_eq!(statements(&format!("create table a (x int);\n{block}\n/\nselect 4 / 2 from a;\nselect 1 from a\n /  \n"), &OR), ["create table a (x int)", block, "select 4 / 2 from a", "select 1 from a"]);
        assert_eq!(statements("create type t as object (x int); select 1 from a", &OR).len(), 2);
    }

    /// Pedido de um app: no SQL Server, o texto pode ir como `varchar`, para a coluna `varchar`
    /// manter o índice; os outros tipos e os outros bancos não mudam.
    #[test]
    fn text_goes_as_varchar_in_sql_server_when_asked() {
        let params = [("nome", DbValue::Text("Ana".into())), ("id", DbValue::Int(1)), ("longo", DbValue::Text("x".repeat(8001)))];
        let sql = "select * from t where nome = :nome and id = :id or nome = :nome or obs = :longo";
        let (text, values) = bind_with(sql, &params, &MS, true).unwrap();
        assert_eq!(text, "select * from t where nome = CAST(@P1 AS VARCHAR(8000)) and id = @P2 or nome = CAST(@P1 AS VARCHAR(8000)) or obs = CAST(@P3 AS VARCHAR(MAX))");
        assert_eq!(values.len(), 3);
        assert_eq!(bind_with(sql, &params, &MS, false).unwrap().0, "select * from t where nome = @P1 and id = @P2 or nome = @P1 or obs = @P3");
        assert_eq!(bind_with("select :nome", &params[..1], &PG, true).unwrap().0, "select $1");
    }
}
