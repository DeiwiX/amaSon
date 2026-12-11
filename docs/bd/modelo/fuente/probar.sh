#!/bin/bash
python3 generar.py ../sql >/dev/null || exit 1
sudo mariadb -e "DROP DATABASE IF EXISTS amason_test; CREATE DATABASE amason_test CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci"
sudo mariadb amason_test < ../sql/esquema_completo.sql 2>&1 | grep -E "ERROR" -A3 | head -20
sudo mariadb amason_test -N -e "select count(*) from information_schema.tables where table_schema='amason_test'"
