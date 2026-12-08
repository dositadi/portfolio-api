build: 
    cargo build --workspace
push m: 
    git add . && git commit -m "{{m}}" && git push origin main
git-clear dir: 
    rm -rf crates/{{dir}}/.git && git rm --cached crates/{{dir}} && git add crates/{{dir}}/

migrate-add name: 
    sqlx migrate add {{name}}

migrate-info: 
    sqlx migrate info

exec-db: 
    docker exec --it portfolio_db psql -U portfolio -p portfolio

# Start the local DB, then run the API and restart it on every save (needs bacon).
dev: 
    docker compose up -d --wait
    bacon server