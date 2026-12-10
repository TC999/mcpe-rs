//! 文本自动换行（源 client/gui/Font.cpp 的 drawWordWrap）。
//! 对应 PORT-CLIENT-118：按空白分词、贪心填行（严格小于行宽）。

/// 源 strtok 的分隔符集合：空格、换行、制表、回车。
pub const WORD_LIMITERS: [char; 4] = [' ', '\n', '\t', '\r'];

/// 源分词：按分隔符拆分，连续分隔符与首尾分隔符都跳过（strtok 语义）。
pub fn split_words(s: &str) -> Vec<&str> {
    s.split(WORD_LIMITERS).filter(|w| !w.is_empty()).collect()
}

/// 源贪心填行。
///
/// 每行以第一个词加尾空格开头；当候选行宽度严格小于 w 时继续追加。
/// width_fn 对应源的 Font::width。
pub fn wrap_lines<F>(words: &[&str], w: f32, mut width_fn: F) -> Vec<String>
where
    F: FnMut(&str) -> f32,
{
    let mut lines = Vec::new();
    let mut pos = 0usize;
    while pos < words.len() {
        let mut line = String::from(words[pos]);
        line.push(' ');
        pos += 1;
        while pos < words.len() {
            let mut candidate = line.clone();
            candidate.push_str(words[pos]);
            if width_fn(&candidate) < w {
                line.push_str(words[pos]);
                line.push(' ');
                pos += 1;
            } else {
                break;
            }
        }
        lines.push(line);
    }
    lines
}
