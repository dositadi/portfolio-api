push m:
    git add . && git commit -m "{{m}}" && git push --set-upstream portfolio-api main

# Start the local DB, then run the API and restart it on every save (needs bacon).
dev:
    docker compose up -d --wait
    bacon server
