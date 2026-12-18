push m:
    git add . && git commit -m "{{m}}" && git push --set-upstream portfolio-api main

# Start the local DB, then run the API and restart it on every save (needs bacon).

migrate-up: 
    docker compose up -d --wait
    sqlx migrate run

migrate-add name:
    sqlx migrate add {{name}}

dev:
    docker compose up -d --wait
    bacon server

heartbeat:
    docker exec portfolio_db psql -U portfolio -c '\d heartbeat'
