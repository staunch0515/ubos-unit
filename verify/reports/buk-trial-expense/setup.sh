#!/bin/sh
# Start a fresh development Server, install the expense Buk, create one person per role
# and the department Sales (manager ines; staff chen, dana). For the trial walk only.
set -eu
: "${KIT:?set KIT}"
export NO_PROXY=127.0.0.1,localhost no_proxy=127.0.0.1,localhost
S=http://127.0.0.1:18080
cd "$(dirname "$0")"
(nohup "$KIT/bin/ubos-server" --memory --preset dev --admin admin:dev-password --web "$KIT/web" --listen 127.0.0.1:18080 > server.log 2>&1 & echo $! > server.pid)
sleep 2
curl -s $S/readyz | cut -c1-40; echo
"$KIT/bin/ubos-dev-install" expense/dist/expense-1.0.0.buk --server $S
TOKEN=$(curl -s -X POST $S/api/v1/identity/sign-in -H 'content-type: application/json' -d '{"username":"admin","password":"dev-password"}' | sed 's/.*"token":"\([^"]*\)".*/\1/')
: > people.txt
mk() {
  DID=$(curl -s -X POST $S/api/v1/identity/principals -H "Authorization: Bearer $TOKEN" -H 'content-type: application/json' -d "{\"kind\":\"human\",\"name\":\"$2\",\"role\":\"$3\"}" | sed 's/.*"did":"\([^"]*\)".*/\1/')
  curl -s -o /dev/null -X POST "$S/api/v1/identity/principals/$DID/password" -H "Authorization: Bearer $TOKEN" -H 'content-type: application/json' -d "{\"username\":\"$1\",\"password\":\"dev-password\"}"
  echo "$1 $DID $3" | tee -a people.txt
}
mk adam "Adam Admin" expense.admin
mk chen "Chen Employee" expense.employee
mk dana "Dana Employee" expense.employee
mk ines "Ines Manager" expense.employee
mk fay "Fay Finance" expense.finance
did() { grep "^$1 " people.txt | cut -d' ' -f2; }
AT=$(curl -s -X POST $S/api/v1/identity/sign-in -H 'content-type: application/json' -d '{"username":"adam","password":"dev-password"}' | sed 's/.*"token":"\([^"]*\)".*/\1/')
curl -s -X POST $S/api/v1/acme/ExpenseDesk/expense-desk/add_department -H "Authorization: Bearer $AT" -H 'content-type: application/json' -d "{\"name\":\"Sales\",\"manager\":\"$(did ines)\"}" | sed 's/.*"result"/result/'; echo
for p in chen dana; do curl -s -X POST $S/api/v1/acme/ExpenseDesk/expense-desk/assign_staff -H "Authorization: Bearer $AT" -H 'content-type: application/json' -d "{\"person\":\"$(did $p)\",\"department\":\"Sales\"}" | sed 's/.*"result"/result/'; echo; done
