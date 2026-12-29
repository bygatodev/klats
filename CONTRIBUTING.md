# Contributing

Bug reports are welcome in English and Ukrainian. Say which system and Klats version you use and what the task was. Remove passwords and private paths from the output before posting it.

Before sending code, run `cargo test --workspace`. Every Ukrainian string needs an English pair in `crates/core/src/words.rs`. A frame around text means that one can type there, so output and labels have no frame. Klats never starts tasks by itself: changes that weaken this will not be accepted.

# Як випустити нову версію

1. Змінити версію в `Cargo.toml` і `crates/setup/Cargo.toml`, виконати `cargo check` в обох теках, щоб оновилися `Cargo.lock`. Дописати `CHANGELOG.md` і переписати `assets/news.txt` (рядки `uk` та `en`). Якщо змінилися бібліотеки, запустити `python3 tools/licenses.py`, а якщо вигляд, то `docs/shots.sh`.
2. Надіслати зміни на GitHub, відкрити **Actions → Release** і натиснути **Run workflow**. З'явиться чернетка випуску, її бачить лише автор.
3. Завантажити з чернетки файли й перевірити їх на своїх комп'ютерах: оновлення поверх старої версії, одне завдання через Claude.
4. Підписати Windows: у чернетці є `Klats-setup-X.Y.Z.exe` і `shcho-novoho.txt`. Відкрити програму «Підпис», перетягнути туди `Klats-setup-X.Y.Z.exe`, у поле «Що нового» вставити текст із `shcho-novoho.txt`, ввести пароль. Поруч з'явиться `Klats.sig`, додати його до чернетки. `klats-setup.exe` у випуску має бути той самий файл, після підпису його замінювати не можна. Відкриті ключі, основний і запасний, лежать в `assets/update.pub`.
   Підписати Android: перетягнути `klats-unsigned.apk` на `klats-key.exe` (`crates/key`), у `%USERPROFILE%\klats-key` має лежати `klats-android.key` із KeePass, першого разу програма створить його. Додати `klats.apk`, а `klats-unsigned.apk`, `Klats-setup-X.Y.Z.exe` і `shcho-novoho.txt` прибрати.
5. Натиснути **Publish release**. Кнопки в README ведуть на останній випуск, міняти їх не треба.
