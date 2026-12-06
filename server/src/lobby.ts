// The list of matches people can join. One instance, named "lobby"; each match tells it when
// it opens, fills, starts and ends.

import { DurableObject } from "cloudflare:workers";
import type { Env } from "./match";
import type { MatchSettings } from "./protocol";

export interface Listing {
  id: string;
  name: string;
  phase: string;
  players: number;
  capacity: number;
  settings: MatchSettings;
  created_at: number;
}

/** Listings are dropped this long after a match was created, whatever state it reports. */
const STALE_MS = 6 * 60 * 60 * 1000;

export class Lobby extends DurableObject<Env> {
  constructor(ctx: DurableObjectState, env: Env) {
    super(ctx, env);
    ctx.storage.sql.exec("CREATE TABLE IF NOT EXISTS matches (id TEXT PRIMARY KEY, created_at INTEGER NOT NULL, listing TEXT NOT NULL)");
  }

  update(listing: Listing) {
    if (listing.phase === "ended") {
      this.ctx.storage.sql.exec("DELETE FROM matches WHERE id = ?", listing.id);
    } else {
      this.ctx.storage.sql.exec("INSERT OR REPLACE INTO matches (id, created_at, listing) VALUES (?, ?, ?)", listing.id, listing.created_at, JSON.stringify(listing));
    }
  }

  /** Matches still waiting for players, newest first. */
  list(): Listing[] {
    this.ctx.storage.sql.exec("DELETE FROM matches WHERE created_at < ?", Date.now() - STALE_MS);
    return this.ctx.storage.sql
      .exec<{ listing: string }>("SELECT listing FROM matches ORDER BY created_at DESC LIMIT 100")
      .toArray()
      .map((row) => JSON.parse(row.listing) as Listing)
      .filter((listing) => listing.phase === "waiting" && listing.players < listing.capacity);
  }
}
