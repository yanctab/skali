import { expect, test } from "vitest";
import { ApiError, createClient, type Client, type Grant } from "./index";

test("panel fetches /api/panel and returns its sections", async () => {
  const tile = {
    id: "hello",
    module: "hello",
    title: "Hello",
    description: "A demo tile",
    icon: "hand",
    route: "/hello",
    state: "available",
    enabled: true,
    section: null,
  };
  const texts = { name: null, label: null, heading: null, description: null, show_welcome: true };
  const answer = { admin: false, ...texts, sections: [{ id: null, title: null, tiles: [tile] }] };
  const fakeFetch: typeof fetch = async (input) =>
    input === "/api/panel" ? Response.json(answer) : new Response(null, { status: 404 });

  const panel = await createClient(fakeFetch).panel();

  expect(panel).toEqual(answer);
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
    return Response.json({
      admin: false,
      name: null,
      label: null,
      heading: null,
      description: null,
      show_welcome: true,
      sections: [],
    });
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

/** How often the client says the session has ended while `ask` is refused. */
async function ended(response: Response, ask: (client: Client) => Promise<unknown>) {
  let times = 0;
  const client = createClient(
    async () => response.clone(),
    () => times++,
  );
  await ask(client).catch(() => {});
  return times;
}

const noSession = Response.json({ reason: "login_required" }, { status: 401 });

test.each<[string, (client: Client) => Promise<unknown>]>([
  ["read", (client) => client.panel()],
  ["write", (client) => client.changePassword("the old passphrase", "a new passphrase")],
])("a 401 to a %s says that the session has ended", async (_, ask) => {
  expect(await ended(noSession, ask)).toBe(1);
});

test.each<[string, Response, (client: Client) => Promise<unknown>]>([
  [
    "a failed login",
    Response.json({ reason: "invalid_credentials" }, { status: 401 }),
    (client) => client.login("ann@club.example", "wrong"),
  ],
  [
    "a wrong current password",
    Response.json({ reason: "invalid_credentials" }, { status: 403 }),
    (client) => client.changePassword("wrong", "a new passphrase"),
  ],
  ["a visitor asking who they are", noSession, (client) => client.me()],
  ["a logout", noSession, (client) => client.logout()],
])("%s says nothing about the session", async (_, response, ask) => {
  expect(await ended(response, ask)).toBe(0);
});

test("a module read fetches the path under the module and returns its answer", async () => {
  const fakeFetch: typeof fetch = async (input) =>
    input === "/api/modules/hello/greeting"
      ? Response.json({ text: "Hello" })
      : new Response(null, { status: 404 });

  const answer = await createClient(fakeFetch).readModule("hello", "/greeting");

  expect(answer).toEqual({ text: "Hello" });
});

test("a refused read says that it is not permitted", async () => {
  let times = 0;
  const client = createClient(
    async () => Response.json({ reason: "forbidden" }, { status: 403 }),
    () => {},
    () => times++,
  );

  await client.readModule("hello", "/greeting").catch(() => {});

  expect(times).toBe(1);
});

test("a module write goes through the same-origin helper, a module read does not need it", async () => {
  const inits: Record<string, RequestInit | undefined> = {};
  const fakeFetch: typeof fetch = async (input, init) => {
    inits[`${init?.method ?? "GET"} ${String(input)}`] = init;
    return Response.json({ text: "Hello" });
  };
  const client = createClient(fakeFetch);

  await client.writeModule("hello", "PUT", "/greeting", { text: "Welcome" });
  await client.readModule("hello", "/greeting");

  expect(inits).toEqual({
    "PUT /api/modules/hello/greeting": expect.objectContaining({
      mode: "same-origin",
      credentials: "same-origin",
      body: JSON.stringify({ text: "Welcome" }),
    }),
    "GET /api/modules/hello/greeting": undefined,
  });
});

test("a module post goes through the same-origin helper and gives the answer", async () => {
  let sent: [string, RequestInit | undefined] | null = null;
  const fakeFetch: typeof fetch = async (input, init) => {
    sent = [String(input), init];
    return Response.json({ result: "stopped" });
  };

  const answer = await createClient(fakeFetch).postModule("games", "/sync/seasons/1", {
    confirm: false,
  });

  expect([answer, sent]).toEqual([
    { result: "stopped" },
    [
      "/api/modules/games/sync/seasons/1",
      expect.objectContaining({ method: "POST", mode: "same-origin", body: '{"confirm":false}' }),
    ],
  ]);
});

test("listing the admin tiles returns them with their settings and grants", async () => {
  const tiles = [
    {
      id: "hello",
      module: "hello",
      title: "Hello",
      enabled: true,
      grants: ["public", "logged_in", { group: "board" }, { user: 7 }],
      rule: { kind: "public" },
      permission: "hello.view",
      on_panel: true,
    },
  ];
  const fakeFetch: typeof fetch = async (input) =>
    input === "/api/admin/tiles" ? Response.json({ tiles }) : new Response(null, { status: 404 });

  expect(await createClient(fakeFetch).listAdminTiles()).toEqual(tiles);
});

test("switching a tile goes through the same-origin helper", async () => {
  const sent: unknown[] = [];
  const fakeFetch: typeof fetch = async (input, init) => {
    sent.push([input, init?.method, init?.mode, init?.credentials, JSON.parse(String(init?.body))]);
    return new Response(null, { status: 204 });
  };

  await createClient(fakeFetch).changeTile("hello", { enabled: false });

  expect(sent).toEqual([
    ["/api/admin/tiles/hello", "PATCH", "same-origin", "same-origin", { enabled: false }],
  ]);
});

test.each<[Grant, unknown, string]>([
  [{ group: "board" }, { kind: "group", group: "board" }, "group/board"],
  ["logged_in", { kind: "logged_in" }, "logged_in"],
  ["public", { kind: "public" }, "public"],
  [{ user: 7 }, { kind: "user", user: 7 }, "user/7"],
])("granting and revoking %o go through the same-origin helper", async (grant, body, path) => {
  const sent: unknown[] = [];
  const fakeFetch: typeof fetch = async (input, init) => {
    sent.push([
      input,
      init?.method,
      init?.mode,
      init?.credentials,
      init?.body && JSON.parse(String(init.body)),
    ]);
    return new Response(null, { status: 204 });
  };
  const client = createClient(fakeFetch);

  await client.grantTile("hello", grant);
  await client.revokeTile("hello", grant);

  const grants = "/api/admin/tiles/hello/grants";
  expect(sent).toEqual([
    [grants, "POST", "same-origin", "same-origin", body],
    [`${grants}/${path}`, "DELETE", "same-origin", "same-origin", undefined],
  ]);
});

test("listUsers calls GET /api/admin/users and returns the users", async () => {
  const user = { ...ann, status: "active", last_login_at: null };
  const fakeFetch: typeof fetch = async (input, init) =>
    !init?.method && input === "/api/admin/users"
      ? Response.json({ users: [user] })
      : new Response(null, { status: 404 });

  expect(await createClient(fakeFetch).listUsers()).toEqual([user]);
});

test("inviteUser posts the email and name through the same-origin helper and returns the user and the link", async () => {
  const answer = {
    user: { ...ann, status: "invited", last_login_at: null },
    link: "https://club.example/setup#s3cret",
  };
  const sent: unknown[] = [];
  const fakeFetch: typeof fetch = async (input, init) => {
    sent.push([input, init?.method, init?.mode, init?.credentials, JSON.parse(String(init?.body))]);
    return Response.json(answer, { status: 201 });
  };

  const invitation = await createClient(fakeFetch).inviteUser({
    email: "ann@club.example",
    name: "Ann",
  });

  const body = { email: "ann@club.example", name: "Ann" };
  expect({ invitation, sent }).toEqual({
    invitation: answer,
    sent: [["/api/admin/users", "POST", "same-origin", "same-origin", body]],
  });
});

test("passwordLink posts through the same-origin helper and returns the link", async () => {
  const answer = { link: "https://club.example/setup#s3cret" };
  const sent: unknown[] = [];
  const fakeFetch: typeof fetch = async (input, init) => {
    sent.push([input, init?.method, init?.mode, init?.credentials, init?.body]);
    return Response.json(answer, { status: 201 });
  };

  const made = await createClient(fakeFetch).passwordLink(1);

  const path = "/api/admin/users/1/password-link";
  expect({ made, sent }).toEqual({
    made: answer,
    sent: [[path, "POST", "same-origin", "same-origin", undefined]],
  });
});

test("registerUser posts the name and returns the user", async () => {
  const sent: unknown[] = [];
  const fakeFetch: typeof fetch = async (input, init) => {
    sent.push([input, init?.method, init?.body]);
    return Response.json({ user: { id: 2 } }, { status: 201 });
  };

  const made = await createClient(fakeFetch).registerUser("Bo Berg");

  expect({ made, sent }).toEqual({
    made: { id: 2 },
    sent: [["/api/admin/users/registered", "POST", '{"name":"Bo Berg"}']],
  });
});

test("addAddress puts the address and returns the link", async () => {
  const answer = { user: { id: 2 }, link: "https://club.example/setup#s3cret", mail: "sent" };
  const sent: unknown[] = [];
  const fakeFetch: typeof fetch = async (input, init) => {
    sent.push([input, init?.method, init?.body]);
    return Response.json(answer);
  };

  const added = await createClient(fakeFetch).addAddress(2, "bo@club.example");

  expect({ added, sent }).toEqual({
    added: answer,
    sent: [["/api/admin/users/2/email", "PUT", '{"email":"bo@club.example"}']],
  });
});

test("a taken email is the one error type with the reason email_taken", async () => {
  const client = createClient(async () =>
    Response.json({ reason: "email_taken" }, { status: 409 }),
  );

  const error = await client
    .inviteUser({ email: "ann@club.example" })
    .catch((error: unknown) => error);

  expect(error).toBeInstanceOf(ApiError);
  expect(error).toMatchObject({ status: 409, reason: "email_taken" });
});

test.each<[string, (client: Client) => Promise<void>, string, string]>([
  ["disableUser", (client) => client.disableUser(7), "POST", "/api/admin/users/7/disable"],
  ["enableUser", (client) => client.enableUser(7), "POST", "/api/admin/users/7/enable"],
  [
    "logoutEverywhere",
    (client) => client.logoutEverywhere(7),
    "POST",
    "/api/admin/users/7/logout-everywhere",
  ],
  ["makeAdmin", (client) => client.makeAdmin(7), "POST", "/api/admin/users/7/admin"],
  ["unmakeAdmin", (client) => client.unmakeAdmin(7), "DELETE", "/api/admin/users/7/admin"],
  ["deleteUser", (client) => client.deleteUser(7), "DELETE", "/api/admin/users/7"],
  ["removeAddress", (client) => client.removeAddress(7), "DELETE", "/api/admin/users/7/email"],
])("%s goes through the same-origin helper", async (_, ask, method, path) => {
  const sent: unknown[] = [];
  const fakeFetch: typeof fetch = async (input, init) => {
    sent.push([input, init?.method, init?.mode, init?.credentials, init?.body]);
    return new Response(null, { status: 204 });
  };

  await ask(createClient(fakeFetch));

  expect(sent).toEqual([[path, method, "same-origin", "same-origin", undefined]]);
});

test("unmaking the last admin is the one error type with the reason last_admin", async () => {
  const client = createClient(async () => Response.json({ reason: "last_admin" }, { status: 409 }));

  const error = await client.unmakeAdmin(1).catch((error: unknown) => error);

  expect(error).toBeInstanceOf(ApiError);
  expect(error).toMatchObject({ status: 409, reason: "last_admin" });
});

test.each<[string, (client: Client) => Promise<void>, string, string, unknown]>([
  [
    "createGroup",
    (client) => client.createGroup({ name: "board", title: "Board" }),
    "POST",
    "/api/admin/groups",
    { name: "board", title: "Board" },
  ],
  [
    "renameGroup",
    (client) => client.renameGroup("board", "committee"),
    "PATCH",
    "/api/admin/groups/board",
    { name: "committee" },
  ],
  [
    "deleteGroup",
    (client) => client.deleteGroup("board"),
    "DELETE",
    "/api/admin/groups/board",
    undefined,
  ],
  [
    "addMember",
    (client) => client.addMember("board", 7),
    "PUT",
    "/api/admin/groups/board/members/7",
    undefined,
  ],
  [
    "removeMember",
    (client) => client.removeMember("board", 7),
    "DELETE",
    "/api/admin/groups/board/members/7",
    undefined,
  ],
])("%s goes through the same-origin helper", async (_, ask, method, path, body) => {
  const sent: unknown[] = [];
  const fakeFetch: typeof fetch = async (input, init) => {
    const json = init?.body === undefined ? undefined : JSON.parse(String(init.body));
    sent.push([input, init?.method, init?.mode, init?.credentials, json]);
    return new Response(null, { status: 204 });
  };

  await ask(createClient(fakeFetch));

  expect(sent).toEqual([[path, method, "same-origin", "same-origin", body]]);
});

test("userTiles calls GET /api/admin/users/{id}/tiles and returns the answer", async () => {
  const answer = {
    admin: false,
    tiles: [
      {
        id: "hello",
        module: "hello",
        title: "Hello",
        enabled: true,
        on_panel: false,
        reasons: ["direct"],
      },
    ],
  };
  const fakeFetch: typeof fetch = async (input, init) =>
    input === "/api/admin/users/7/tiles" && !init?.method
      ? Response.json(answer)
      : new Response(null, { status: 404 });

  expect(await createClient(fakeFetch).userTiles(7)).toEqual(answer);
});

test("listGroups calls GET /api/admin/groups and returns the groups", async () => {
  const groups = [{ name: "board", title: "Board", members: [1], tiles: [] }];
  const fakeFetch: typeof fetch = async (input, init) =>
    input === "/api/admin/groups" && !init?.method
      ? Response.json({ groups })
      : new Response(null, { status: 404 });

  expect(await createClient(fakeFetch).listGroups()).toEqual(groups);
});

test.each([
  [409, "name_taken"],
  [422, "invalid_name"],
  [422, "reserved_name"],
])(
  "a group name refused with %i %s is the one error type with that reason",
  async (status, reason) => {
    const client = createClient(async () => Response.json({ reason }, { status }));

    const error = await client.createGroup({ name: "board" }).catch((error: unknown) => error);

    expect(error).toBeInstanceOf(ApiError);
    expect(error).toMatchObject({ status, reason });
  },
);

test("the theme is read and changed", async () => {
  const calls: unknown[] = [];
  const stored = { hero: "#17402f", accent: null, primary: null, logo: null };
  const fakeFetch: typeof fetch = async (input, init) => {
    calls.push([init?.method ?? "GET", String(input), init?.body]);
    return init?.method ? new Response(null, { status: 204 }) : Response.json(stored);
  };
  const client = createClient(fakeFetch);

  const theme = await client.theme();
  await client.updateTheme({ hero: "#17402f", secondary: "#9b2d40", page: null });

  expect([theme, calls]).toEqual([
    stored,
    [
      ["GET", "/api/theme", undefined],
      [
        "PATCH",
        "/api/admin/theme",
        JSON.stringify({ hero: "#17402f", secondary: "#9b2d40", page: null }),
      ],
    ],
  ]);
});

test("a change of the theme is asked about and undone", async () => {
  const calls: unknown[] = [];
  const fakeFetch: typeof fetch = async (input, init) => {
    calls.push([init?.method ?? "GET", String(input)]);
    return init?.method ? new Response(null, { status: 204 }) : Response.json({ available: true });
  };
  const client = createClient(fakeFetch);

  const available = await client.canUndoTheme();
  await client.undoTheme();

  expect([available, calls]).toEqual([
    true,
    [
      ["GET", "/api/admin/theme/undo"],
      ["POST", "/api/admin/theme/undo"],
    ],
  ]);
});

test("a logo is uploaded as the file it is, and removed", async () => {
  const calls: unknown[] = [];
  const fakeFetch: typeof fetch = async (input, init) => {
    calls.push([init?.method, String(input), init?.body, init?.headers]);
    return new Response(null, { status: 204 });
  };
  const file = new Blob(["png"], { type: "image/png" });

  const client = createClient(fakeFetch);
  await client.uploadLogo(file);
  await client.removeLogo();

  expect(calls).toEqual([
    ["PUT", "/api/admin/theme/logo", file, undefined],
    ["DELETE", "/api/admin/theme/logo", undefined, undefined],
  ]);
});

test("a background image is uploaded and removed at its own route", async () => {
  const calls: unknown[] = [];
  const fakeFetch: typeof fetch = async (input, init) => {
    calls.push([init?.method, String(input), init?.body, init?.headers]);
    return new Response(null, { status: 204 });
  };
  const file = new Blob(["png"], { type: "image/png" });

  const client = createClient(fakeFetch);
  await client.uploadBackgroundImage(file);
  await client.removeBackgroundImage();

  expect(calls).toEqual([
    ["PUT", "/api/admin/theme/background-image", file, undefined],
    ["DELETE", "/api/admin/theme/background-image", undefined, undefined],
  ]);
});

test.each([
  [413, "image_too_large"],
  [415, "unsupported_image"],
])("a file refused with %i %s is the one error type with that reason", async (status, reason) => {
  const client = createClient(async () => Response.json({ reason }, { status }));

  const error = await client.uploadLogo(new Blob()).catch((error: unknown) => error);

  expect(error).toBeInstanceOf(ApiError);
  expect(error).toMatchObject({ status, reason });
});

test("a module delete sends no body", async () => {
  let sent: [string, RequestInit | undefined] | null = null;
  const fakeFetch: typeof fetch = async (input, init) => {
    sent = [String(input), init];
    return new Response(null, { status: 204 });
  };

  await createClient(fakeFetch).writeModule("games", "DELETE", "/admin/seasons/1");

  expect(sent).toEqual([
    "/api/modules/games/admin/seasons/1",
    { method: "DELETE", mode: "same-origin", credentials: "same-origin" },
  ]);
});

test("a file is sent to a module as it is, and the answer is given", async () => {
  let sent: [string, RequestInit | undefined] | null = null;
  const fakeFetch: typeof fetch = async (input, init) => {
    sent = [String(input), init];
    return Response.json({ title: "rules" });
  };
  const file = new Blob(["# Rules"], { type: "text/markdown" });

  const answer = await createClient(fakeFetch).sendFile(
    "context",
    "/admin/documents/convert?name=rules.md",
    file,
  );

  expect([answer, sent]).toEqual([
    { title: "rules" },
    [
      "/api/modules/context/admin/documents/convert?name=rules.md",
      expect.objectContaining({ method: "POST", mode: "same-origin", body: file }),
    ],
  ]);
});

test("the general settings are read from /api/admin/settings", async () => {
  const fakeFetch: typeof fetch = async (input) =>
    input === "/api/admin/settings"
      ? Response.json({ timezone: "Europe/Stockholm", language: "sv" })
      : new Response(null, { status: 404 });

  expect(await createClient(fakeFetch).settings()).toEqual({
    timezone: "Europe/Stockholm",
    language: "sv",
  });
});

test("the general settings are saved with a PUT to /api/admin/settings", async () => {
  const calls: unknown[] = [];
  const fakeFetch: typeof fetch = async (input, init) => {
    calls.push([init?.method, String(input), init?.body]);
    return new Response(null, { status: 204 });
  };

  await createClient(fakeFetch).updateSettings({ timezone: "Pacific/Auckland" });

  expect(calls).toEqual([["PUT", "/api/admin/settings", '{"timezone":"Pacific/Auckland"}']]);
});
