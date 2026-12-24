use std::{
    cmp::Ordering,
    io,
    str::FromStr,
    sync::{Arc, Mutex},
};

use console::{Key, Term};

#[cfg(feature = "completion")]
use crate::completion::Completion;
#[cfg(feature = "history")]
use crate::history::History;
use crate::{
    theme::{render::TermThemeRenderer, SimpleTheme, Theme},
    validate::InputValidator,
    Result,
};

type InputValidatorCallback<'a, T> = Arc<Mutex<dyn FnMut(&T) -> Option<String> + 'a>>;

/// Renders an input prompt.
///
/// ## Example
///
/// ```rust,no_run
/// use dialoguer::Input;
///
/// fn main() {
///     let name: String = Input::new()
///         .with_prompt("Your name?")
///         .interact_text()
///         .unwrap();
///
///     println!("Your name is: {}", name);
/// }
/// ```
///
/// It can also be used with turbofish notation:
///
/// ```rust,no_run
/// use dialoguer::Input;
///
/// fn main() {
///     let name = Input::<String>::new()
///         .with_prompt("Your name?")
///         .interact_text()
///         .unwrap();
///
///     println!("Your name is: {}", name);
/// }
/// ```
#[derive(Clone)]
pub struct Input<'a, T> {
    prompt: String,
    post_completion_text: Option<String>,
    report: bool,
    default: Option<T>,
    show_default: bool,
    initial_text: Option<String>,
    theme: &'a dyn Theme,
    permit_empty: bool,
    validator: Option<InputValidatorCallback<'a, T>>,
    #[cfg(feature = "history")]
    history: Option<Arc<Mutex<&'a mut dyn History<T>>>>,
    #[cfg(feature = "completion")]
    completion: Option<&'a dyn Completion>,
}

impl<T> Default for Input<'static, T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Input<'_, T> {
    /// Creates an input prompt with default theme.
    pub fn new() -> Self {
        Self::with_theme(&SimpleTheme)
    }

    /// Sets the input prompt.
    pub fn with_prompt<S: Into<String>>(mut self, prompt: S) -> Self {
        self.prompt = prompt.into();
        self
    }

    /// Changes the prompt text to the post completion text after input is complete
    pub fn with_post_completion_text<S: Into<String>>(mut self, post_completion_text: S) -> Self {
        self.post_completion_text = Some(post_completion_text.into());
        self
    }

    /// Returns the text to show in place of the prompt once input is complete.
    fn completion_prompt(&self) -> &str {
        self.post_completion_text.as_deref().unwrap_or(&self.prompt)
    }

    /// Indicates whether to report the input value after interaction.
    ///
    /// The default is to report the input value.
    pub fn report(mut self, val: bool) -> Self {
        self.report = val;
        self
    }

    /// Sets initial text that user can accept or erase.
    pub fn with_initial_text<S: Into<String>>(mut self, val: S) -> Self {
        self.initial_text = Some(val.into());
        self
    }

    /// Sets a default.
    ///
    /// Out of the box the prompt does not have a default and will continue
    /// to display until the user inputs something and hits enter. If a default is set the user
    /// can instead accept the default with enter.
    pub fn default(mut self, value: T) -> Self {
        self.default = Some(value);
        self
    }

    /// Enables or disables submitting empty input.
    ///
    /// Pressing Enter on an empty input accepts a configured [default](Self::default),
    /// even when this option is enabled. To offer text that the user can erase
    /// and submit as an empty string, use [initial text](Self::with_initial_text).
    pub fn allow_empty(mut self, val: bool) -> Self {
        self.permit_empty = val;
        self
    }

    /// Disables or enables the default value display.
    ///
    /// The default behaviour is to append [`default`](#method.default) to the prompt to tell the
    /// user what is the default value.
    ///
    /// This method does not affect existence of default value, only its display in the prompt!
    pub fn show_default(mut self, val: bool) -> Self {
        self.show_default = val;
        self
    }
}

impl<'a, T> Input<'a, T> {
    /// Creates an input prompt with a specific theme.
    ///
    /// ## Example
    ///
    /// ```rust,no_run
    /// use dialoguer::{theme::ColorfulTheme, Input};
    ///
    /// fn main() {
    ///     let name: String = Input::with_theme(&ColorfulTheme::default())
    ///         .interact()
    ///         .unwrap();
    /// }
    /// ```
    pub fn with_theme(theme: &'a dyn Theme) -> Self {
        Self {
            prompt: "".into(),
            post_completion_text: None,
            report: true,
            default: None,
            show_default: true,
            initial_text: None,
            theme,
            permit_empty: false,
            validator: None,
            #[cfg(feature = "history")]
            history: None,
            #[cfg(feature = "completion")]
            completion: None,
        }
    }

    /// Enable history processing
    ///
    /// ## Example
    ///
    /// ```rust,no_run
    /// use std::{collections::VecDeque, fmt::Display};
    /// use dialoguer::{History, Input};
    ///
    /// struct MyHistory {
    ///     history: VecDeque<String>,
    /// }
    ///
    /// impl Default for MyHistory {
    ///     fn default() -> Self {
    ///         MyHistory {
    ///             history: VecDeque::new(),
    ///         }
    ///     }
    /// }
    ///
    /// impl<T: ToString> History<T> for MyHistory {
    ///     fn read(&self, pos: usize) -> Option<String> {
    ///         self.history.get(pos).cloned()
    ///     }
    ///
    ///     fn write(&mut self, val: &T)
    ///     where
    ///     {
    ///         self.history.push_front(val.to_string());
    ///     }
    /// }
    ///
    /// fn main() {
    ///     let mut history = MyHistory::default();
    ///
    ///     let input = Input::<String>::new()
    ///         .history_with(&mut history)
    ///         .interact_text()
    ///         .unwrap();
    /// }
    /// ```
    #[cfg(feature = "history")]
    pub fn history_with<H>(mut self, history: &'a mut H) -> Self
    where
        H: History<T>,
    {
        self.history = Some(Arc::new(Mutex::new(history)));
        self
    }

    /// Enable completion
    #[cfg(feature = "completion")]
    pub fn completion_with<C>(mut self, completion: &'a C) -> Self
    where
        C: Completion,
    {
        self.completion = Some(completion);
        self
    }
}

impl<'a, T> Input<'a, T>
where
    T: 'a,
{
    /// Registers a validator.
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// use dialoguer::Input;
    ///
    /// fn main() {
    ///     let mail: String = Input::new()
    ///         .with_prompt("Enter email")
    ///         .validate_with(|input: &String| -> Result<(), &str> {
    ///             if input.contains('@') {
    ///                 Ok(())
    ///             } else {
    ///                 Err("This is not a mail address")
    ///             }
    ///         })
    ///         .interact()
    ///         .unwrap();
    /// }
    /// ```
    pub fn validate_with<V>(mut self, mut validator: V) -> Self
    where
        V: InputValidator<T> + 'a,
        V::Err: ToString,
    {
        let mut old_validator_func = self.validator.take();

        self.validator = Some(Arc::new(Mutex::new(move |value: &T| -> Option<String> {
            if let Some(old) = old_validator_func.as_mut() {
                if let Some(err) = old.lock().unwrap()(value) {
                    return Some(err);
                }
            }

            match validator.validate(value) {
                Ok(()) => None,
                Err(err) => Some(err.to_string()),
            }
        })));

        self
    }
}

impl<T> Input<'_, T>
where
    T: Clone + ToString + FromStr,
    <T as FromStr>::Err: ToString,
{
    /// Enables the user to enter a printable ascii sequence and returns the result.
    ///
    /// Its difference from [`interact`](Self::interact) is that it only allows ascii characters for string,
    /// while [`interact`](Self::interact) allows virtually any character to be used e.g arrow keys.
    ///
    /// Readline-like editing is supported: Ctrl-U deletes from the cursor to the start of
    /// the input, Ctrl-W deletes the previous word, and Ctrl-V inserts the next character
    /// literally (including control characters).
    ///
    /// The dialog is rendered on stderr.
    pub fn interact_text(self) -> Result<T> {
        self.interact_text_on(&Term::stderr())
    }

    /// Like [`interact_text`](Self::interact_text) but allows a specific terminal to be set.
    pub fn interact_text_on(mut self, term: &Term) -> Result<T> {
        if !term.is_term() {
            return Err(io::Error::new(io::ErrorKind::NotConnected, "not a terminal").into());
        }

        let mut render = TermThemeRenderer::new(term, self.theme);

        loop {
            let default_string = self.default.as_ref().map(ToString::to_string);

            let prompt_len = render.input_prompt(
                &self.prompt,
                if self.show_default {
                    default_string.as_deref()
                } else {
                    None
                },
            )?;

            let mut chars: Vec<char> = Vec::new();
            let mut position = 0;
            #[cfg(feature = "history")]
            let mut hist_pos = 0;

            if let Some(initial) = self.initial_text.as_ref() {
                term.write_str(initial)?;
                chars = initial.chars().collect();
                position = chars.len();
            }
            term.flush()?;

            let mut literal_next = false;
            loop {
                let key = term.read_key()?;

                if literal_next {
                    literal_next = false;
                    if let Key::Char(chr) = key {
                        insert_char(term, &mut chars, &mut position, chr)?;
                    }
                    continue;
                }

                match key {
                    Key::Backspace if position > 0 => {
                        delete_prev_char(term, &mut chars, &mut position, prompt_len)?;
                    }
                    Key::Char('\x15') => {
                        // Ctrl-U: kill from the cursor to the start of the input.
                        while position > 0 {
                            delete_prev_char(term, &mut chars, &mut position, prompt_len)?;
                        }
                    }
                    Key::Char('\x17') => {
                        // Ctrl-W: delete the word before the cursor.
                        let start = previous_word_start(&chars, position);
                        while position > start {
                            delete_prev_char(term, &mut chars, &mut position, prompt_len)?;
                        }
                    }
                    Key::Char('\x16') => {
                        // Ctrl-V: insert the next character literally.
                        literal_next = true;
                    }
                    Key::Char(chr) if !chr.is_ascii_control() => {
                        insert_char(term, &mut chars, &mut position, chr)?;
                    }
                    Key::ArrowLeft if position > 0 => {
                        if (position + prompt_len) % term.size().1 as usize == 0 {
                            term.move_cursor_up(1)?;
                            term.move_cursor_right(term.size().1 as usize)?;
                        } else {
                            term.move_cursor_left(1)?;
                        }
                        position -= 1;
                        term.flush()?;
                    }
                    Key::ArrowRight if position < chars.len() => {
                        if (position + prompt_len) % (term.size().1 as usize - 1) == 0 {
                            term.move_cursor_down(1)?;
                            term.move_cursor_left(term.size().1 as usize)?;
                        } else {
                            term.move_cursor_right(1)?;
                        }
                        position += 1;
                        term.flush()?;
                    }
                    Key::UnknownEscSeq(seq) if seq == vec!['b'] => {
                        let line_size = term.size().1 as usize;
                        let nb_space = chars[..position]
                            .iter()
                            .rev()
                            .take_while(|c| c.is_whitespace())
                            .count();
                        let find_last_space = chars[..position - nb_space]
                            .iter()
                            .rposition(|c| c.is_whitespace());

                        // If we find a space we set the cursor to the next char else we set it to the beginning of the input
                        if let Some(mut last_space) = find_last_space {
                            if last_space < position {
                                last_space += 1;
                                let new_line = (prompt_len + last_space) / line_size;
                                let old_line = (prompt_len + position) / line_size;
                                let diff_line = old_line - new_line;
                                if diff_line != 0 {
                                    term.move_cursor_up(old_line - new_line)?;
                                }

                                let new_pos_x = (prompt_len + last_space) % line_size;
                                let old_pos_x = (prompt_len + position) % line_size;
                                let diff_pos_x = new_pos_x as i64 - old_pos_x as i64;
                                //println!("new_pos_x = {}, old_pos_x = {}, diff = {}", new_pos_x, old_pos_x, diff_pos_x);
                                if diff_pos_x < 0 {
                                    term.move_cursor_left(-diff_pos_x as usize)?;
                                } else {
                                    term.move_cursor_right((diff_pos_x) as usize)?;
                                }
                                position = last_space;
                            }
                        } else {
                            term.move_cursor_left(position)?;
                            position = 0;
                        }

                        term.flush()?;
                    }
                    Key::UnknownEscSeq(seq) if seq == vec!['f'] => {
                        let line_size = term.size().1 as usize;
                        let find_next_space =
                            chars[position..].iter().position(|c| c.is_whitespace());

                        // If we find a space we set the cursor to the next char else we set it to the beginning of the input
                        if let Some(mut next_space) = find_next_space {
                            let nb_space = chars[position + next_space..]
                                .iter()
                                .take_while(|c| c.is_whitespace())
                                .count();
                            next_space += nb_space;
                            let new_line = (prompt_len + position + next_space) / line_size;
                            let old_line = (prompt_len + position) / line_size;
                            term.move_cursor_down(new_line - old_line)?;

                            let new_pos_x = (prompt_len + position + next_space) % line_size;
                            let old_pos_x = (prompt_len + position) % line_size;
                            let diff_pos_x = new_pos_x as i64 - old_pos_x as i64;
                            if diff_pos_x < 0 {
                                term.move_cursor_left(-diff_pos_x as usize)?;
                            } else {
                                term.move_cursor_right((diff_pos_x) as usize)?;
                            }
                            position += next_space;
                        } else {
                            let new_line = (prompt_len + chars.len()) / line_size;
                            let old_line = (prompt_len + position) / line_size;
                            term.move_cursor_down(new_line - old_line)?;

                            let new_pos_x = (prompt_len + chars.len()) % line_size;
                            let old_pos_x = (prompt_len + position) % line_size;
                            let diff_pos_x = new_pos_x as i64 - old_pos_x as i64;
                            match diff_pos_x.cmp(&0) {
                                Ordering::Less => {
                                    term.move_cursor_left((-diff_pos_x - 1) as usize)?;
                                }
                                Ordering::Equal => {}
                                Ordering::Greater => {
                                    term.move_cursor_right((diff_pos_x) as usize)?;
                                }
                            }
                            position = chars.len();
                        }

                        term.flush()?;
                    }
                    #[cfg(feature = "completion")]
                    Key::ArrowRight | Key::Tab => {
                        if let Some(completion) = &self.completion {
                            let input: String = chars.clone().into_iter().collect();
                            if let Some(x) = completion.get(&input) {
                                term.clear_chars(chars.len())?;
                                chars.clear();
                                position = 0;
                                for ch in x.chars() {
                                    chars.insert(position, ch);
                                    position += 1;
                                }
                                term.write_str(&x)?;
                                term.flush()?;
                            }
                        }
                    }
                    #[cfg(feature = "history")]
                    Key::ArrowUp => {
                        let line_size = term.size().1 as usize;
                        if let Some(history) = &self.history {
                            if let Some(previous) = history.lock().unwrap().read(hist_pos) {
                                hist_pos += 1;
                                let mut chars_len = chars.len();
                                while ((prompt_len + chars_len) / line_size) > 0 {
                                    term.clear_chars(chars_len)?;
                                    if (prompt_len + chars_len) % line_size == 0 {
                                        chars_len -= std::cmp::min(chars_len, line_size);
                                    } else {
                                        chars_len -= std::cmp::min(
                                            chars_len,
                                            (prompt_len + chars_len + 1) % line_size,
                                        );
                                    }
                                    if chars_len > 0 {
                                        term.move_cursor_up(1)?;
                                        term.move_cursor_right(line_size)?;
                                    }
                                }
                                term.clear_chars(chars_len)?;
                                chars.clear();
                                position = 0;
                                for ch in previous.chars() {
                                    chars.insert(position, ch);
                                    position += 1;
                                }
                                term.write_str(&previous)?;
                                term.flush()?;
                            }
                        }
                    }
                    #[cfg(feature = "history")]
                    Key::ArrowDown => {
                        let line_size = term.size().1 as usize;
                        if let Some(history) = &self.history {
                            let mut chars_len = chars.len();
                            while ((prompt_len + chars_len) / line_size) > 0 {
                                term.clear_chars(chars_len)?;
                                if (prompt_len + chars_len) % line_size == 0 {
                                    chars_len -= std::cmp::min(chars_len, line_size);
                                } else {
                                    chars_len -= std::cmp::min(
                                        chars_len,
                                        (prompt_len + chars_len + 1) % line_size,
                                    );
                                }
                                if chars_len > 0 {
                                    term.move_cursor_up(1)?;
                                    term.move_cursor_right(line_size)?;
                                }
                            }
                            term.clear_chars(chars_len)?;
                            chars.clear();
                            position = 0;
                            // Move the history position back one in case we have up arrowed into it
                            // and the position is sitting on the next to read
                            if let Some(pos) = hist_pos.checked_sub(1) {
                                hist_pos = pos;
                                // Move it back again to get the previous history entry
                                if let Some(pos) = pos.checked_sub(1) {
                                    if let Some(previous) = history.lock().unwrap().read(pos) {
                                        for ch in previous.chars() {
                                            chars.insert(position, ch);
                                            position += 1;
                                        }
                                        term.write_str(&previous)?;
                                    }
                                }
                            }
                            term.flush()?;
                        }
                    }
                    Key::Enter => break,
                    _ => (),
                }
            }
            let input = chars.iter().collect::<String>();

            term.clear_line()?;
            render.clear()?;

            if chars.is_empty() {
                if let Some(ref default) = self.default {
                    if let Some(ref mut validator) = self.validator {
                        if let Some(err) = validator.lock().unwrap()(default) {
                            render.error(&err)?;
                            continue;
                        }
                    }

                    if self.report {
                        render.input_prompt_selection(
                            self.completion_prompt(),
                            &default.to_string(),
                        )?;
                    }
                    term.flush()?;
                    return Ok(default.clone());
                } else if !self.permit_empty {
                    continue;
                }
            }

            match input.parse::<T>() {
                Ok(value) => {
                    #[cfg(feature = "history")]
                    if let Some(history) = &mut self.history {
                        history.lock().unwrap().write(&value);
                    }

                    if let Some(ref mut validator) = self.validator {
                        if let Some(err) = validator.lock().unwrap()(&value) {
                            render.error(&err)?;
                            continue;
                        }
                    }

                    if self.report {
                        render.input_prompt_selection(self.completion_prompt(), &input)?;
                    }
                    term.flush()?;

                    return Ok(value);
                }
                Err(err) => {
                    render.error(&err.to_string())?;
                    continue;
                }
            }
        }
    }

    /// Enables user interaction and returns the result.
    ///
    /// Allows any characters as input, including e.g arrow keys.
    /// Some of the keys might have undesired behavior.
    /// For more limited version, see [`interact_text`](Self::interact_text).
    ///
    /// If the user confirms the result is `true`, `false` otherwise.
    /// The dialog is rendered on stderr.
    pub fn interact(self) -> Result<T> {
        self.interact_on(&Term::stderr())
    }

    /// Like [`interact`](Self::interact) but allows a specific terminal to be set.
    pub fn interact_on(mut self, term: &Term) -> Result<T> {
        if !term.is_term() {
            return Err(io::Error::new(io::ErrorKind::NotConnected, "not a terminal").into());
        }

        let mut render = TermThemeRenderer::new(term, self.theme);

        loop {
            let default_string = self.default.as_ref().map(ToString::to_string);

            render.input_prompt(
                &self.prompt,
                if self.show_default {
                    default_string.as_deref()
                } else {
                    None
                },
            )?;
            term.flush()?;

            let input = if let Some(initial_text) = self.initial_text.as_ref() {
                term.read_line_initial_text(initial_text)?
            } else {
                term.read_line()?
            };

            render.add_line();
            term.clear_line()?;
            render.clear()?;

            if input.is_empty() {
                if let Some(ref default) = self.default {
                    if let Some(ref mut validator) = self.validator {
                        if let Some(err) = validator.lock().unwrap()(default) {
                            render.error(&err)?;
                            continue;
                        }
                    }

                    if self.report {
                        render.input_prompt_selection(
                            self.completion_prompt(),
                            &default.to_string(),
                        )?;
                    }
                    term.flush()?;
                    return Ok(default.clone());
                } else if !self.permit_empty {
                    continue;
                }
            }

            match input.parse::<T>() {
                Ok(value) => {
                    if let Some(ref mut validator) = self.validator {
                        if let Some(err) = validator.lock().unwrap()(&value) {
                            render.error(&err)?;
                            continue;
                        }
                    }

                    if self.report {
                        render.input_prompt_selection(self.completion_prompt(), &input)?;
                    }
                    term.flush()?;

                    return Ok(value);
                }
                Err(err) => {
                    render.error(&err.to_string())?;
                    continue;
                }
            }
        }
    }
}

/// Inserts `chr` at the cursor and redraws the rest of the input.
fn insert_char(
    term: &Term,
    chars: &mut Vec<char>,
    position: &mut usize,
    chr: char,
) -> io::Result<()> {
    chars.insert(*position, chr);
    *position += 1;
    let tail: String = chars[*position - 1..].iter().collect();
    term.write_str(&tail)?;
    term.move_cursor_left(tail.chars().count() - 1)?;
    term.flush()?;
    Ok(())
}

/// Deletes the character before the cursor and redraws the input.
fn delete_prev_char(
    term: &Term,
    chars: &mut Vec<char>,
    position: &mut usize,
    prompt_len: usize,
) -> io::Result<()> {
    *position -= 1;
    chars.remove(*position);
    let line_size = term.size().1 as usize;
    // Case we want to delete last char of a line so the cursor is at the beginning of the next line
    if (*position + prompt_len) % (line_size - 1) == 0 {
        term.clear_line()?;
        term.move_cursor_up(1)?;
        term.move_cursor_right(line_size + 1)?;
    } else {
        term.clear_chars(1)?;
    }

    let tail: String = chars[*position..].iter().collect();

    if !tail.is_empty() {
        term.write_str(&tail)?;

        let total = *position + prompt_len + tail.chars().count();
        let total_line = total / line_size;
        let line_cursor = (*position + prompt_len) / line_size;
        term.move_cursor_up(total_line - line_cursor)?;

        term.move_cursor_left(line_size)?;
        term.move_cursor_right((*position + prompt_len) % line_size)?;
    }

    term.flush()?;
    Ok(())
}

/// Returns the index at which the word before `position` starts.
///
/// Whitespace is treated as the word separator; whitespace directly before the
/// cursor is skipped before looking for the start of the word.
fn previous_word_start(chars: &[char], position: usize) -> usize {
    let mut start = position;
    while start > 0 && chars[start - 1].is_whitespace() {
        start -= 1;
    }
    while start > 0 && !chars[start - 1].is_whitespace() {
        start -= 1;
    }
    start
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clone() {
        let input = Input::<String>::new().with_prompt("Your name");

        let _ = input.clone();
    }

    #[test]
    fn test_completion_prompt() {
        let input = Input::<String>::new().with_prompt("Your name");
        assert_eq!(input.completion_prompt(), "Your name");

        let input = input
            .with_post_completion_text("Name")
            .default("Alice".to_string());
        assert_eq!(input.completion_prompt(), "Name");
    }

    #[test]
    fn previous_word_start_finds_word_boundaries() {
        let chars = |s: &str| s.chars().collect::<Vec<_>>();

        assert_eq!(previous_word_start(&chars("foo bar  "), 9), 4);
        assert_eq!(previous_word_start(&chars("foo bar"), 7), 4);
        assert_eq!(previous_word_start(&chars("foo bar"), 5), 4);
        assert_eq!(previous_word_start(&chars("foo bar"), 4), 0);
        assert_eq!(previous_word_start(&chars("foo bar"), 3), 0);
        assert_eq!(previous_word_start(&chars("   "), 3), 0);
        assert_eq!(previous_word_start(&chars(""), 0), 0);
        assert_eq!(previous_word_start(&chars("héllo 世界"), 8), 6);
    }

    #[test]
    fn insert_and_delete_prev_char_update_buffer() {
        let term = Term::buffered_stderr();
        let mut chars = "ac".chars().collect::<Vec<_>>();
        let mut position = 1;

        insert_char(&term, &mut chars, &mut position, 'b').unwrap();
        assert_eq!(chars.iter().collect::<String>(), "abc");
        assert_eq!(position, 2);

        delete_prev_char(&term, &mut chars, &mut position, 0).unwrap();
        assert_eq!(chars.iter().collect::<String>(), "ac");
        assert_eq!(position, 1);
    }

    #[test]
    fn ctrl_w_style_kill_removes_previous_word() {
        let term = Term::buffered_stderr();
        let mut chars = "foo bar  ".chars().collect::<Vec<_>>();
        let mut position = chars.len();

        let start = previous_word_start(&chars, position);
        while position > start {
            delete_prev_char(&term, &mut chars, &mut position, 0).unwrap();
        }

        assert_eq!(chars.iter().collect::<String>(), "foo ");
        assert_eq!(position, 4);
    }

    #[test]
    fn insert_char_keeps_literal_control_characters() {
        let term = Term::buffered_stderr();
        let mut chars = "ab".chars().collect::<Vec<_>>();
        let mut position = 2;

        insert_char(&term, &mut chars, &mut position, '\x15').unwrap();
        assert_eq!(chars, vec!['a', 'b', '\x15']);
        assert_eq!(position, 3);
    }
}
