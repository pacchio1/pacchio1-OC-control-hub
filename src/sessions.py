"""Read OpenCode's local v2 history. Embedded in the Rune executable."""
import json
import os
from pathlib import Path
import sqlite3
import sys
import time

def clean(value, size=180):
    return " ".join(str(value or "").replace("\0", "").split())[:size]

def recent(db, sid, limit):
    return db.execute("""
        SELECT p.type,p.data,p.time_updated FROM
        (SELECT id,seq FROM session_message WHERE session_id=? AND type='assistant'
         ORDER BY seq DESC LIMIT ?) m JOIN session_part p ON p.message_id=m.id
        WHERE p.type IN ('tool','text') ORDER BY m.seq DESC,p.ordinal DESC LIMIT ?
    """, (sid, limit, limit))

def describe(row, parts):
    agent = row["agent"] or ""
    kind = "review" if "review" in agent else "search" if agent in ("plan","explore","search") else "coding" if agent.startswith(("build","coding")) else "misti"
    activity = agent or "—"
    for typ, data, _ in parts:
        if typ != "tool":
            continue
        tool = json.loads(data)
        name = tool.get("name","")
        state = tool.get("state") or {}
        args = state.get("input") or {}
        if not isinstance(args,dict):
            args = {}
        if "review" in str(args.get("subagent_type","")) or "review" in agent:
            kind = "review"
        elif name in ("read","grep","glob","webfetch","websearch","search","list","codesearch"):
            kind = "search"
        elif name in ("edit","write","apply_patch","patch"):
            kind = "coding"
        elif name in ("task","agent"):
            kind = "subagenti"
        target = next((args.get(k) for k in ("description","filePath","path","pattern","query") if args.get(k)), "")
        activity = clean(f"{name} · {target}" if target else name)
        if state.get("status") in ("error","failed"):
            activity += " (errore)"
        break
    return kind, activity

def price_list():
    cache = Path(os.getenv("XDG_CACHE_HOME") or Path.home()/".cache")
    try:
        catalog = json.loads((cache/"opencode/models.json").read_text())
        return {provider+"/"+mid: item["cost"]
                for provider, entry in catalog.items()
                for mid, item in entry.get("models", {}).items()
                if isinstance(item.get("cost"), dict)}
    except (OSError, ValueError, AttributeError):
        return {}


def estimate(prices, model, tokens, recorded):
    # USD per million tokens, using only exact catalog IDs.
    rates = prices.get(model)
    if rates is None:
        if model.endswith(("-free", ":free")) and recorded == 0:
            return 0
        return None
    if rates.get("tiers") or rates.get("context_over_200k"):
        return None
    cost = 0
    for amount, field in zip(tokens, ("input", "output", "output", "cache_read", "cache_write")):
        if amount:
            rate = rates.get(field)
            if not isinstance(rate, (int, float)):
                return None
            cost += rate * amount
    return cost / 1_000_000


def statistics(db, sessions):
    # Bucket individual replies before grouping: sessions can span several days
    # and switch models. Never add the session counters a second time.
    now = time.time() * 1000
    totals = {}
    prices = price_list()
    primary = {}
    savings = {}
    for msg in db.execute("""
        SELECT session_id, time_created, data->>'$.agent' AS agent,
               data->>'$.model.providerID' AS provider,
               coalesce(data->>'$.model.id', data->>'$.model.modelID') AS model,
               data->'$.tokens' AS usage, data->>'$.cost' AS cost
        FROM session_message WHERE type='assistant' ORDER BY time_created,seq
    """):
        usage = json.loads(msg["usage"] or "null")
        if not usage:
            continue
        cache = usage.get("cache") or {}
        sid = msg["session_id"]
        root = sessions[sid]
        visited = set()
        while root["parent_id"] in sessions and root["id"] not in visited:
            visited.add(root["id"])
            root = sessions[root["parent_id"]]
        days = (now - msg["time_created"]) / 86400000
        bucket = sum(days >= n for n in (1, 7, 30))
        model = "/".join(filter(None, (msg["provider"], msg["model"]))) or "Sconosciuto"
        agent = msg["agent"] or sessions[sid]["agent"] or "Sconosciuto"
        day = time.strftime("%Y-%m-%d", time.localtime(msg["time_created"]/1000))
        key = (bucket, root["id"], sid, clean(model), clean(agent), day)
        counts = totals.setdefault(key, [0]*5)
        tokens = [int(value or 0) for value in (usage.get("input"), usage.get("output"),
                  usage.get("reasoning"), cache.get("read"), cache.get("write"))]
        for i, value in enumerate(tokens):
            counts[i] += value
        if sid == root["id"]:
            primary[sid] = (model, msg["cost"])
        baseline, recorded = primary.get(root["id"], ("", None))
        delta = savings.get(key, 0)
        if baseline != model and delta is not None and any(tokens):
            actual = estimate(prices, model, tokens, msg["cost"])
            reference = estimate(prices, baseline, tokens, recorded)
            delta = None if actual is None or reference is None else delta + reference - actual
        savings[key] = delta
    for key, counts in totals.items():
        title = clean(sessions[key[1]]["title"]) or key[1]
        print(*key[:5], title, *counts, key[5], savings[key], sep="\t")

def tray_states(now):
    folder = Path.home()/".config/opencode-tray"
    signals = {}
    for file in folder.glob("router-live-*.json"):
        try:
            payload = json.loads(file.read_text())
            ts = payload["ts"]
            if not 0 <= now*1000-ts < 25000:
                continue
            for entry in payload["rows"]:
                sid = entry["id"]
                if ts > signals.get(sid, (0,))[0]:
                    signals[sid] = (ts, entry)
        except (OSError, ValueError, KeyError, TypeError):
            continue
    return {sid: value for sid, (_, value) in signals.items()}


def session_model(row, event, db=None):
    if event and event.get("model"):
        return clean(event["model"])
    model = None
    if db is not None:
        last = db.execute("""
            SELECT data->'$.model' FROM session_message
            WHERE session_id=? AND type='assistant'
              AND coalesce(data->>'$.model.id', data->>'$.model.modelID') IS NOT NULL
            ORDER BY seq DESC LIMIT 1
        """, (row["id"],)).fetchone()
        if last:
            model = json.loads(last[0])
    model = model or json.loads(row["model"] or "{}") or {}
    name = model.get("id") or model.get("modelID")
    return "/".join(filter(None, (model.get("providerID"), name))) if name else "—"


def main():
    root = Path(os.getenv("XDG_DATA_HOME") or Path.home()/".local/share")/"opencode"
    path = root/(os.getenv("OPENCODE_DB") or "opencode.db")
    db = sqlite3.connect(path.absolute().as_uri()+"?mode=ro", uri=True, timeout=1)
    db.row_factory = sqlite3.Row
    db.execute("BEGIN")
    rows = db.execute("""SELECT id,parent_id,title,directory,model,agent,time_updated,
        time_busy,time_idle,time_suspended,time_archived,idle_outcome FROM session_v2
        ORDER BY time_updated DESC""").fetchall()
    sessions = {r["id"]:r for r in rows}
    if sys.argv[1:] == ["--stats"]:
        return statistics(db, sessions)
    children = {}
    for r in rows:
        children.setdefault(r["parent_id"],[]).append(r)
    now = time.time()
    signals = tray_states(now)
    def info(r, summary=False):
        sid = r["id"]
        live = not (r["time_suspended"] or r["time_archived"]) and (r["time_busy"] or 0) > (r["time_idle"] or 0)
        parts = list(recent(db,sid,12 if summary else 3))
        kind, action = describe(r,parts)
        stamp = max([r["time_updated"]]+[p[2] for p in parts])
        status = "in corso" if live else "sospesa" if r["time_suspended"] else {
            "succeeded":"completata","failed":"errore","interrupted":"interrotta"
        }.get(r["idle_outcome"],"inattiva")
        event = signals.get(sid)
        if event:
            state = event["state"]
            live = state in ("working","shell","attention","quota")
            status = {"working":"in corso","shell":"esecuzione","quota":"quota esaurita",
                      "attention":"in attesa","idle":"a riposo"}.get(state,state)
            tool = clean(event.get("activity")).lower()
            action = clean(event.get("reason")) or tool or "—"
            if state == "idle":
                action = "—"
                kind = "idle"
            elif "review" in (r["agent"] or "") or "review" in tool:
                kind = "review"
            elif tool in ("read","grep","glob","webfetch","websearch","search","list","codesearch"):
                kind = "search"
            elif tool in ("task","agent","subagent"):
                kind = "subagenti"
            elif tool in ("edit","write","apply_patch","patch"):
                kind = "coding"
            elif state == "shell":
                kind = "shell"

        title = clean(r["title"]) or sid
        if summary:
            request = db.execute("""SELECT data FROM session_message WHERE session_id=? AND type='user'
                ORDER BY seq DESC LIMIT 1""",(sid,)).fetchone()
            text = next((clean(json.loads(p[1]).get("text"),700) for p in parts if p[0]=="text"),"")
            activity = "elaborazione" if action == "modello" else action
            print(f"{r['agent'] or 'Sessione'} · {status} · {kind} · {activity}")
            print(f"Modello · {session_model(r, event, db)}")
            tools = [json.loads(p[1]) for p in parts if p[0]=="tool"]
            if tools:
                states = [(t.get("state") or {}).get("status") for t in tools]
                print(f"Ultime operazioni · {states.count('completed')} riuscite, {sum(x in ('error','failed') for x in states)} errori")
            print(clean(json.loads(request[0]).get("text"),280) if request else title)
            if text:
                print(text)
            else:
                print("Nessuna risposta testuale recente.")
        return live, stamp, kind, action, status, title

    def descendants(sid):
        pending = list(children.get(sid,[]))
        seen = {sid}
        while pending:
            child = pending.pop()
            if child["id"] not in seen:
                seen.add(child["id"])
                yield child
                pending.extend(children.get(child["id"],[]))

    if len(sys.argv)>1:
        sid = sys.argv[1]
        info(sessions[sid], True)
        for child in descendants(sid):
            print("\nSubagente ·",clean(child["title"]))
            info(child, True)
        return
    result = []
    for r in rows:
        if r["parent_id"] in sessions:
            continue
        live, stamp, kind, action, status, title = info(r)
        subs = []
        signal = r["id"] in signals
        priority = {"quota esaurita":4,"in attesa":3,"in corso":2,"esecuzione":1}
        turn = db.execute("SELECT time_created FROM session_message WHERE session_id=? AND type='user' ORDER BY seq DESC LIMIT 1", (r["id"],)).fetchone()
        def last_edit(row):
            return db.execute("""
                SELECT 1 FROM session_message m JOIN session_part p ON p.message_id=m.id
                WHERE m.session_id=? AND m.time_created>=? AND p.type='tool'
                AND p.data->>'$.name' IN ('edit','write','apply_patch','patch')
                AND p.data->>'$.state.status'='completed' LIMIT 1
            """,(row["id"],turn[0] if turn else 0)).fetchone() is not None
        edited = last_edit(r)
        for child in descendants(r["id"]):
            busy, updated, phase, task, outcome, name = info(child)
            edited = edited or last_edit(child)
            if busy and priority.get(outcome,0)>priority.get(status,0):
                status = outcome
                action = f"{child['agent'] or name} · {task}"
                kind = "subagenti"
                signal = child["id"] in signals
            live |= busy
            stamp = max(stamp,updated)
            subs.append(f"{child['agent'] or name} · {outcome} · {phase} · {task}")
        model = session_model(r, signals.get(r["id"]))
        age = max(0,int(now-stamp/1000))
        seen = "ora" if age<10 else f"{age}s fa" if age<60 else f"{age//60} min fa" if age<3600 else time.strftime("%d/%m/%y %H:%M",time.localtime(stamp/1000))
        fields = [r["id"],str(int(live)),Path(r["directory"]).name or "/",r["directory"],model,kind,seen,title,status,action,"\n".join(subs),str(int(signal)),str(int(edited))]
        result.append((priority.get(status,0),stamp,"\t".join(v.replace("\t"," ").replace("\n","\x1e") for v in fields)))
    for _,_,record in sorted(result,reverse=True):
        print(record)

try:
    main()
except (OSError, sqlite3.Error, ValueError, KeyError) as error:
    sys.exit(f"Storico OpenCode non disponibile · {error}")
