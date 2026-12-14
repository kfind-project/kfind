# 데이터베이스 연동 시험

격리한 시험용 MySQL 데이터베이스와 MongoDB replica set의 데이터베이스 이름을
포함한 연결 URI를 MYSQL_URL과 MONGO_URL로 설정합니다. MySQL 연결은 utf8mb4,
MongoDB 단일 노드는 directConnection=true를 사용합니다. 저장소 루트에서 실행합니다.

```sh
scripts/build-npm-package.sh
npm install --prefix target/db --ignore-scripts --no-save mysql2@3.26.6 mongodb@7.10.0
node tools/database/test.mjs
```

시험은 임시 MySQL 테이블과 프로세스별 MongoDB 컬렉션에서 실행됩니다.
standalone에서는 `STANDALONE=1`을 설정해 고정 원문으로 검사합니다.
[MySQL](../../docs/mysql.md)과 [MongoDB](../../docs/mongodb.md)의 필드 순서,
접근 조건, 두 SQL 모드와 두 collation에서 동기·비동기 결과를 비교합니다.
