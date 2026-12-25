# Пробні завдання: tools/demo.sh <тека обміну>
R=$1; mkdir -p "$R/inbox" "$R/library" "$R/archive"
cat > "$R/inbox/1224-system.toml" <<'Z'
title = "Стан комп'ютера"
about = "Лише читає відомості, нічого не змінює."
[[ask]]
id = "drive"
label = "Який диск перевірити"
kind = "choice"
options = ["C", "D"]
[[ask]]
id = "token"
label = "Пароль для перевірки"
kind = "secret"
default = "tayemno"
[[step]]
title = "Система й пам'ять"
shell = "bash"
code = '''
uname -sr
free -h
echo "диск: $KLATS_DRIVE, пароль: $KLATS_TOKEN"
'''
[[step]]
title = "Довга робота з питанням"
about = "Рахує, а тоді питає ім'я."
shell = "bash"
code = '''
for i in $(seq 1 5); do printf '\rпоступ %s0%%' $i; sleep 0.3; done; echo
read -p "Як вас звати? " n; echo "Вітаю, $n"
'''
[[step]]
title = "Перевірити кабель"
shell = "manual"
about = "Переконайтеся, що кабель мережі вставлено, і натисніть «Зроблено»."
Z
cat > "$R/inbox/1224-clean.toml" <<'Z'
title = "Прибрати тимчасові файли збірки"
[[step]]
shell = "bash"
admin = true
danger = "видаляє теку build, відновити її не можна"
code = "rm -rf ~/build"
Z
printf 'step = 1\n' > "$R/inbox/bad.toml"
printf '# title: Показати дату\ndate\n' > "$R/library/date.sh"
