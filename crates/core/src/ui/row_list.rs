//! 設定の一覧の行と画面用のキーを扱う。

/// 画面の要素（開いた状態・フォーカス）を保つためだけのキー。
pub type RowKey = u64;

/// 一覧の1行。key は画面用で、設定の保存には渡さない。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row<T> {
    /// 画面の要素を保つためのキー。
    pub key: RowKey,
    /// 保存する項目。
    pub item: T,
}

/// 設定画面で編集する一覧（置き換え辞書・定型文）。
/// 書きかけを消さないよう画面側が行を持ち、空の行は足した直後の書きかけとして保存するが、溜めない。
/// 保存が必要な操作はコールバックを呼ばず、保存が必要かを bool で返す。
pub struct RowList<T> {
    /// 画面に出している行の並び。
    pub rows: Vec<Row<T>>,
    next_key: RowKey,
    is_blank: Box<dyn Fn(&T) -> bool>,
    name: Box<dyn Fn(&T) -> String>,
}

impl<T: Clone + PartialEq> RowList<T> {
    /// 最初の一覧を写す。前に足したまま閉じた空の行は、次に保存したとき設定からも消えるよう写さない。
    pub fn new(
        items: Vec<T>,
        is_blank: impl Fn(&T) -> bool + 'static,
        name: impl Fn(&T) -> String + 'static,
    ) -> Self {
        let mut list = Self {
            rows: Vec::new(),
            next_key: 0,
            is_blank: Box::new(is_blank),
            name: Box::new(name),
        };
        for item in items {
            if !(list.is_blank)(&item) {
                let row = list.make_row(item);
                list.rows.push(row);
            }
        }
        list
    }

    fn make_row(&mut self, item: T) -> Row<T> {
        let key = self.next_key;
        self.next_key += 1;
        Row { key, item }
    }

    /// 行から画面用のキーを除いた、保存する項目の一覧。
    pub fn items(&self) -> Vec<T> {
        self.rows.iter().map(|row| row.item.clone()).collect()
    }

    /// key の行の位置。
    pub fn position(&self, key: RowKey) -> Option<usize> {
        self.rows.iter().position(|row| row.key == key)
    }

    /// key の行の中身。
    pub fn get_mut(&mut self, key: RowKey) -> Option<&mut T> {
        self.rows
            .iter_mut()
            .find(|row| row.key == key)
            .map(|row| &mut row.item)
    }

    /// 設定の今の中身を写し直す。画面で変えていても写し、前と同じ行は欄がすべて同じか名前が同じ行から key を引き継ぐ。
    /// 保存の答えを待っている間は、古い並びで上書きされないよう、写した並びの保存が必要と返す。
    pub fn recopy(&mut self, items: Vec<T>, saving: bool) -> bool {
        let mut unused = self.rows.clone();
        let mut keys = Vec::new();
        for item in &items {
            let index = unused.iter().position(|row| row.item == *item);
            keys.push(index.map(|index| unused.remove(index).key));
        }
        for (item, key) in items.iter().zip(&mut keys) {
            if key.is_none() {
                let index = unused
                    .iter()
                    .position(|row| (self.name)(&row.item) == (self.name)(item));
                *key = index.map(|index| unused.remove(index).key);
            }
        }
        let mut rows = Vec::new();
        for (item, key) in items.into_iter().zip(keys) {
            if !(self.is_blank)(&item) || key.is_some() {
                rows.push(match key {
                    Some(key) => Row { key, item },
                    None => self.make_row(item),
                });
            }
        }
        self.rows = rows;
        saving
    }

    /// 行を末尾に足し、足した行と保存が必要かを返す。
    pub fn add(&mut self, items: Vec<T>) -> (Vec<Row<T>>, bool) {
        let rows: Vec<_> = items.into_iter().map(|item| self.make_row(item)).collect();
        self.rows.extend(rows.clone());
        (rows, true)
    }

    /// 書くための空の行を返す。空の行が残っていればそれを、無ければ末尾に足した行を返す。
    pub fn add_blank(&mut self, blank: T) -> (Row<T>, bool) {
        if let Some(row) = self.rows.iter().find(|row| (self.is_blank)(&row.item)) {
            return (row.clone(), false);
        }
        let row = self.make_row(blank);
        self.rows.push(row.clone());
        (row, true)
    }

    /// 欄がすべて空の行を捨てる。書きかけでない行は残し、捨てたときだけ保存が必要と返す。
    pub fn drop_blanks(&mut self) -> bool {
        let len = self.rows.len();
        self.rows.retain(|row| !(self.is_blank)(&row.item));
        len != self.rows.len()
    }

    /// 指定の行を取り除き、保存が必要と返す。
    pub fn remove(&mut self, index: usize) -> bool {
        if index < self.rows.len() {
            self.rows.remove(index);
        }
        true
    }

    /// 行を from から to へ動かす（「…」メニューの移動用）。端を越える指定は何もしない。
    pub fn move_row(&mut self, from: usize, to: usize) -> bool {
        if from >= self.rows.len() || to >= self.rows.len() || from == to {
            return false;
        }
        let row = self.rows.remove(from);
        self.rows.insert(to, row);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Clone, Debug, PartialEq, Eq)]
    struct Item {
        name: String,
        body: String,
    }

    fn item(name: &str, body: &str) -> Item {
        Item {
            name: name.into(),
            body: body.into(),
        }
    }

    fn list(items: Vec<Item>) -> RowList<Item> {
        RowList::new(
            items,
            |item| item.name.is_empty() && item.body.is_empty(),
            |item| item.name.clone(),
        )
    }

    #[test]
    fn discards_blank_rows_when_copying() {
        let r = list(vec![item("a", ""), item("", ""), item("b", "")]);
        assert_eq!(r.items(), vec![item("a", ""), item("b", "")]);
    }

    #[test]
    fn returns_existing_blank_without_adding() {
        let mut r = list(vec![item("a", "")]);
        let (added, save) = r.add_blank(item("", ""));
        assert!(save);
        let (again, save) = r.add_blank(item("", ""));
        assert!(!save);
        assert_eq!(added, again);
        assert_eq!(r.rows.len(), 2);
    }

    #[test]
    fn drops_only_blank_rows_and_saves_only_if_needed() {
        let mut r = list(vec![item("a", "")]);
        assert!(!r.drop_blanks());
        r.add_blank(item("", ""));
        assert!(r.drop_blanks());
        assert_eq!(r.items(), vec![item("a", "")]);
    }

    #[test]
    fn saves_added_and_reordered_items_without_keys() {
        let mut r = list(vec![item("一つ目", ""), item("二つ目", "")]);
        assert!(r.add(vec![item("新しい行", "")]).1);
        assert!(r.move_row(2, 0));
        assert_eq!(
            r.items(),
            vec![item("新しい行", ""), item("一つ目", ""), item("二つ目", "")]
        );
    }

    #[test]
    fn keeps_existing_keys_when_rows_are_inserted() {
        let mut r = list(vec![item("A", ""), item("B", "")]);
        let a = r.rows[0].key;
        let b = r.rows[1].key;
        assert!(!r.recopy(
            vec![item("A", ""), item("届いた行", ""), item("B", "")],
            false
        ));
        assert_eq!(
            r.items(),
            vec![item("A", ""), item("届いた行", ""), item("B", "")]
        );
        assert_eq!(r.rows[0].key, a);
        assert_eq!(r.rows[2].key, b);
        assert_ne!(r.rows[1].key, a);
        assert_ne!(r.rows[1].key, b);
    }

    #[test]
    fn preserves_key_by_name_when_body_changes() {
        let mut r = list(vec![item("A", "前の本文"), item("B", "")]);
        let key = r.rows[0].key;
        r.recopy(vec![item("B", ""), item("A", "新しい本文")], false);
        assert_eq!(
            r.rows[1],
            Row {
                key,
                item: item("A", "新しい本文")
            }
        );
    }

    #[test]
    fn recopies_after_edits_and_keeps_in_progress_blank() {
        let mut r = list(vec![item("A", "")]);
        let blank = r.add_blank(item("", "")).0;
        r.recopy(
            vec![item("A", ""), item("", ""), item("B", "届いた行")],
            false,
        );
        assert_eq!(
            r.items(),
            vec![item("A", ""), item("", ""), item("B", "届いた行")]
        );
        assert_eq!(r.rows[1].key, blank.key);
    }

    #[test]
    fn saves_recopied_rows_when_save_is_pending() {
        let mut r = list(vec![item("A", "")]);
        r.rows[0].item.body = "書きかけ".into();
        let received = vec![item("A", ""), item("B", "届いた行")];
        assert!(r.recopy(received.clone(), true));
        assert_eq!(r.items(), received);
    }

    #[test]
    fn does_not_give_key_of_missing_new_row_to_another_row() {
        let mut r = list(vec![item("A", "")]);
        let added = r.add(vec![item("書きかけ", "")]).0;
        r.recopy(vec![item("A", ""), item("B", "届いた行")], true);
        assert_ne!(r.rows[1].key, added[0].key);
    }
}
