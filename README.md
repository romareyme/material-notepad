# Material Notepad

Лёгкий текстовый редактор для Windows 10 и 11. Подходит для заметок, кода и файлов XML, JSON, Markdown и CSV.

**[Скачать установщик](https://github.com/romareyme/material-notepad/releases/latest)** · [Все версии](https://github.com/romareyme/material-notepad/releases)

- **XML.** Дерево с фильтром, путь до текущего элемента и сворачивание блоков. Редактор распознаёт Windows-1251 из заголовка XML и сохраняет файл в этой кодировке.
- **Редактирование.** Вкладки, перенос длинных строк, подсветка синтаксиса, поиск и замена в файле, поиск по папке.
- **Просмотр.** Регулируемый предпросмотр Markdown и CSV, сравнение вкладок, светлая и тёмная темы.
- **Сессия.** Восстановление открытых вкладок и несохранённого текста.

Откройте XML и нажмите **Structure** справа на панели. Чтобы свернуть или развернуть блок, щёлкните стрелку рядом с номером строки. Поиск открывается по `Ctrl+F`, замена — по `Ctrl+H`.

## Сборка

Выполните `cargo build --release --locked`. Для установщика скомпилируйте `installer/MaterialNotepad.iss` в Inno Setup 6.

Проект основан на идее [Notepad Next](https://github.com/dail8859/notepad-next) и использует [egui](https://github.com/emilk/egui). Лицензия [GPL-3.0-or-later](LICENSE).
