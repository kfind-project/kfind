#!/bin/bash
set -euo pipefail
export PGHOST=127.0.0.1 PGUSER=postgres
export PGPASSWORD=$(openssl rand -hex 16)
pg= my= mo=
cleanup() {
  for id in "$pg" "$my" "$mo"; do
    if [[ -n "$id" ]]; then docker stop -t 2 "$id"; fi
  done
}
trap cleanup EXIT
pg=$(docker run -d --rm -p 127.0.0.1::5432 -e POSTGRES_PASSWORD="$PGPASSWORD" postgres:17)
my=$(docker run -d --rm -p 127.0.0.1::3306 -e MYSQL_ROOT_PASSWORD="$PGPASSWORD" -e MYSQL_ROOT_HOST=% mysql:8.4)
mo=$(docker run -d --rm -p 127.0.0.1::27017 mongo:8.0)
port(){ docker port "$1" "$2" | cut -d: -f2; }
export PGPORT=$(port "$pg" 5432)
export MYSQL_URL="mysql://root:$PGPASSWORD@127.0.0.1:$(port "$my" 3306)/mysql"
export MONGO_URL="mongodb://127.0.0.1:$(port "$mo" 27017)/cancel?directConnection=true"
for i in {1..60}; do
  if docker exec "$my" mysqladmin ping -h127.0.0.1 --silent && docker exec "$pg" pg_isready -U postgres; then break; fi
  sleep 1
done
export MYSQL_SERVER_KEY=$(docker exec "$my" cat /var/lib/mysql/public_key.pem)
node tools/database/cancel.mjs
