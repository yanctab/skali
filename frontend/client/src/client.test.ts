import { expect, test } from "vitest";
import { ApiError, createClient } from "./index";

test("panel fetches /api/panel and returns its tiles", async () => {
  const tile = {
    id: "hello",
    module: "hello",
    title: "Hello",
    description: "A demo tile",
    icon: "hand",
    route: "/hello",
    state: "available",
    enabled: true,
  };
  const fakeFetch: typeof fetch = async (input) =>
    input === "/api/panel" ? Response.json({ tiles: [tile] }) : new Response(null, { status: 404 });

  const panel = await createClient(fakeFetch).panel();

  expect(panel.tiles).toEqual([tile]);
});

const ann = {
  id: 1,
  email: "ann@club.example",
  display_name: "Ann",
  is_admin: false,
  groups: [],
  scoped_roles: [],
};

/** A server that knows one user, noting the calls it gets. */
function server() {
  const calls: string[] = [];
  const bodies: unknown[] = [];
  const fakeFetch: typeof fetch = async (input, init) => {
    const call = `${init?.method ?? "GET"} ${String(input)}`;
    calls.push(call);
    if (init?.body) {
      bodies.push(JSON.parse(String(init.body)));
    }
    switch (call) {
      case "GET /api/me":
        return Response.json(ann);
      case "POST /api/auth/login":
        return new Response(null, { status: 200 });
      case "POST /api/auth/logout":
        return new Response(null, { status: 204 });
      default:
        return new Response(null, { status: 404 });
    }
  };
  return { client: createClient(fakeFetch), calls, bodies };
}

test("login posts the credentials and returns the user from /api/me", async () => {
  const { client, calls, bodies } = server();

  const user = await client.login("ann@club.example", "a long passphrase");

  expect({ user, calls, bodies }).toEqual({
    user: ann,
    calls: ["POST /api/auth/login", "GET /api/me"],
    bodies: [{ email: "ann@club.example", password: "a long passphrase", stay_logged_in: true }],
  });
});

test("logout posts to /api/auth/logout", async () => {
  const { client, calls } = server();

  await client.logout();

  expect(calls).toEqual(["POST /api/auth/logout"]);
});

test("me returns the user", async () => {
  expect(await server().client.me()).toEqual(ann);
});

test("me returns null for a visitor", async () => {
  const visitor: typeof fetch = async () => new Response(null, { status: 401 });

  expect(await createClient(visitor).me()).toBeNull();
});

test("writes go through the same-origin helper, reads are plain requests", async () => {
  const inits: Record<string, RequestInit | undefined> = {};
  const fakeFetch: typeof fetch = async (input, init) => {
    inits[`${init?.method ?? "GET"} ${String(input)}`] = init;
    return Response.json({ tiles: [] });
  };
  const client = createClient(fakeFetch);

  await client.login("ann@club.example", "a long passphrase");
  await client.logout();
  await client.panel();

  const sameOrigin = { mode: "same-origin", credentials: "same-origin" };
  expect(inits).toEqual({
    "POST /api/auth/login": expect.objectContaining(sameOrigin),
    "POST /api/auth/logout": expect.objectContaining(sameOrigin),
    "GET /api/me": undefined,
    "GET /api/panel": undefined,
  });
});

/** The error a login gets when the server answers with `response`. */
async function refusal(response: Response): Promise<unknown> {
  const client = createClient(async () => response);
  return client.login("ann@club.example", "a long passphrase").catch((error: unknown) => error);
}

test.each([
  [400, "expired"],
  [401, "invalid_credentials"],
  [403, "cross_site"],
  [404, "not_found"],
  [422, "weak_password"],
  [429, "too_many_attempts"],
])("a %i becomes the one error type with its reason", async (status, reason) => {
  const error = await refusal(Response.json({ reason }, { status }));

  expect(error).toBeInstanceOf(ApiError);
  expect(error).toMatchObject({ status, reason });
});

test("a refused password keeps its weakness", async () => {
  const body = { reason: "weak_password", weakness: "too_short" };

  const error = await refusal(Response.json(body, { status: 422 }));

  expect(error).toMatchObject({ weakness: "too_short" });
});

test("another failure is a generic error", async () => {
  const error = await refusal(new Response(null, { status: 500 }));

  expect(error).toBeInstanceOf(Error);
  expect(error).not.toBeInstanceOf(ApiError);
});

test("redeeming a link posts the secret and the new password", async () => {
  const sent: unknown[] = [];
  const fakeFetch: typeof fetch = async (input, init) => {
    sent.push([init?.method, input, JSON.parse(String(init?.body))]);
    return new Response(null, { status: 204 });
  };

  await createClient(fakeFetch).redeemLink("s3cret", "a long passphrase");

  expect(sent).toEqual([
    ["POST", "/api/auth/links/redeem", { secret: "s3cret", password: "a long passphrase" }],
  ]);
});

test("changing the password posts the current and the new one", async () => {
  const sent: unknown[] = [];
  const fakeFetch: typeof fetch = async (input, init) => {
    sent.push([init?.method, input, JSON.parse(String(init?.body))]);
    return new Response(null, { status: 204 });
  };

  await createClient(fakeFetch).changePassword("the old passphrase", "a new passphrase");

  expect(sent).toEqual([
    ["POST", "/api/me/password", { current: "the old passphrase", new: "a new passphrase" }],
  ]);
});
