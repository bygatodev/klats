# Contributing

Bug reports are welcome in English and Ukrainian. Say which system and Klats version you use and what the task was. Remove passwords and private paths from the output before posting it.

Before sending code, run `cargo test --workspace`. Every Ukrainian string needs an English pair in `crates/core/src/words.rs`. A frame around text means that one can type there, so output and labels have no frame. Klats never starts tasks by itself: changes that weaken this will not be accepted.

# Як випустити нову версію

1. Змінити версію в `Cargo.toml` і `crates/setup/Cargo.toml`, виконати `cargo check` в обох теках, щоб оновилися `Cargo.lock`. Дописати `CHANGELOG.md` і переписати `assets/news.txt` (рядки `uk` та `en`). Якщо змінилися бібліотеки, запустити `python3 tools/licenses.py`, а якщо вигляд, то `docs/shots.sh`.
2. Надіслати зміни на GitHub, відкрити **Actions → Release** і натиснути **Run workflow**. З'явиться чернетка випуску, її бачить лише автор.
3. Завантажити з чернетки файли й перевірити їх на своїх комп'ютерах: оновлення поверх старої версії, одне завдання через Claude.
4. Підписати: зберегти `klats-update.key` із KeePass у `%USERPROFILE%\klats-key`, покласти поруч `klats-setup.exe` і `klats-setup.txt` із чернетки, перетягнути exe на `klats-key.exe` (`crates/key`). Додати `klats-setup.sig` до чернетки, видалити ключ із диска. Після підпису інсталятор замінювати не можна. Так само підписати Android: `klats-unsigned.apk` на `klats-key.exe`, поруч має лежати `klats-android.key` (першого разу програма створить його). `klats.apk` додати до чернетки, `klats-unsigned.apk` прибрати.
5. Натиснути **Publish release**. Кнопки в README ведуть на останній випуск, міняти їх не треба.
