// The only way the frontend talks to the server. The types are written by
// hand and match the server's JSON (ADR 0013).

export type TileState = "available" | "login_required" | "not_permitted";

export interface PanelTile {
  id: string;
  module: string;
  title: string;
  description: string;
  icon: string | null;
  route: string | null;
  state: TileState;
  enabled: boolean;
  /** Always null: a section of the panel config has no id. */
  section: number | null;
  /** What the tile says on its card; null when it says nothing. */
  note: TileNote | null;
}

/** A short line of a tile about itself; `attention` when something needs doing. */
export interface TileNote {
  text: string;
  tone: "neutral" | "attention";
}

/**
 * A section of the panel config; the leading one, of the tiles in none, has no
 * title. The id is null for every one.
 */
export interface PanelSection {
  id: number | null;
  title: string | null;
  tiles: PanelTile[];
}

/** Who was let use a tile: a group's members, one user, all logged-in users or anyone. */
export type Grant = { group: string } | { user: number } | "logged_in" | "public";

/** Who a tile's code lets it be available to. */
export type Rule =
  | { kind: "public" }
  | { kind: "logged_in" }
  | { kind: "role"; role: string }
  | { kind: "scoped"; role: string; scope_type: string };

/** A tile of the build as admins list them. */
export interface AdminTile {
  id: string;
  module: string;
  title: string;
  /** The availability rule; only a public one may be granted to the public. */
  rule: Rule | null;
  enabled: boolean;
  grants: Grant[];
  /** The permission that makes the tile available. */
  permission: string | null;
  /**
   * False when the panel config does not list the tile: the panel has no card
   * for it, but access to it counts all the same.
   */
  on_panel: boolean;
}

/** Why a user has a tile: their own grant, a group's by name, or one for more people. */
export type TileReason = "direct" | { group: string } | "logged_in" | "public";

/** A tile some grant gives a user. */
export interface UserTile {
  id: string;
  module: string;
  title: string;
  /** False while the tile is switched off, when nobody can use it. */
  enabled: boolean;
  /** False when the panel config does not list the tile. */
  on_panel: boolean;
  reasons: TileReason[];
}

export interface UserTileList {
  /** An admin may use every tile that is switched on, listed or not. */
  admin: boolean;
  tiles: UserTile[];
}

export interface TileChange {
  enabled: boolean;
}

export interface Panel {
  admin: boolean;
  /** The texts of the panel config, each null when it gives none or a blank one. */
  name: string | null;
  label: string | null;
  heading: string | null;
  description: string | null;
  /** False hides the header; then only an admin gets its texts. */
  show_welcome: boolean;
  sections: PanelSection[];
}

/**
 * The colours an admin chose, each `#rrggbb`, and the address of the logo they
 * uploaded; null is skali's default. And the background of the panel.
 */
export interface Theme {
  hero: string | null;
  accent: string | null;
  primary: string | null;
  secondary: string | null;
  page: string | null;
  logo: string | null;
  /** What is behind the panel; `image` only while one is uploaded. */
  background: "plain" | "image";
  /** The address of the uploaded background image. */
  background_image: string | null;
  /** The language in force, such as `sv`. */
  language: string;
}

/** What is left out stays as it is. A colour given as `null` is skali's default. */
export interface ThemeChange {
  hero?: string | null;
  accent?: string | null;
  primary?: string | null;
  secondary?: string | null;
  page?: string | null;
  background?: "plain" | "image";
}

/** The settings that hold for the whole of skali; for admins. */
export interface Settings {
  /** An IANA name, such as `Europe/Stockholm`. */
  timezone: string;
  /** The language in force, such as `sv`. */
  language: string;
}

export type SettingsChange = Partial<Settings>;

/** How the connection to the mail server is protected. */
export type MailEncryption = "none" | "starttls" | "tls";

/** The mail settings in force (ADR 0033). The password is in no answer. */
export interface MailSettings {
  /** The deployment's settings are changed there, not in skali. */
  source: "deployment" | "stored" | "none";
  state: "configured" | "test_inbox" | "not_configured" | "password_unreadable";
  settings: {
    host: string;
    port: number;
    tls: MailEncryption;
    user: string | null;
    from: string;
    from_name: string | null;
    test_inbox: boolean;
  } | null;
  password_set: boolean;
  /** Why stored settings leave mail not set up. */
  problem: "no_password" | "password_unreadable" | null;
  /** Whether the deployment has a key, without which no password is stored. */
  key: boolean;
}

/** What became of the test mail an admin asked for. */
export interface MailTest {
  /** Why it was not sent; null when it was. */
  failure:
    | "not_configured"
    | "password_unreadable"
    | "unreachable"
    | "encryption"
    | "login"
    | "refused"
    | "timed_out"
    | "not_sent"
    | null;
  /** The three digits of a refusal. */
  code: string | null;
  /** The admin's own address. */
  to: string;
  /** The server in force, as `host:port`. */
  server: string | null;
  test_inbox: boolean;
}

/** All the mail settings at once. */
export interface MailSettingsChange {
  host: string;
  /** Left out, it is 587. */
  port?: number;
  tls: MailEncryption;
  user?: string;
  /** Left out, the stored one is kept if it is for the same server. */
  password?: string;
  from: string;
  from_name?: string;
  test_inbox: boolean;
}

/** How skali serves MCP; for admins. */
export interface McpSettings {
  enabled: boolean;
  anonymous: boolean;
  /** Null is the default name. */
  server_name: string | null;
  /** Null is the default instructions. */
  instructions: string | null;
  /** What one address may ask of `/mcp`. */
  requests_per_minute: number;
  default_name: string;
  default_instructions: string;
  /** What a client is given to connect to. */
  address: string;
}

/** What is left out stays as it is; an empty text goes back to the default. */
export interface McpSettingsChange {
  enabled?: boolean;
  anonymous?: boolean;
  server_name?: string;
  instructions?: string;
  /** From 10 to 600. */
  requests_per_minute?: number;
}

export interface Group {
  name: string;
  title: string;
  /** The ids of the users in it. */
  members: number[];
  /** The ids of the tiles of the build granted to it. */
  tiles: string[];
}

export interface User {
  id: number;
  email: string;
  display_name: string;
  is_admin: boolean;
  groups: string[];
  scoped_roles: { role: string; scope_type: string; scope_id: string }[];
}

/** `registered` is a name without an email address: no login and no mail. */
export type UserStatus = "registered" | "invited" | "active" | "disabled";

/** An account as admins list them. */
export interface UserSummary extends Omit<User, "email"> {
  /** Null for a registered user. */
  email: string | null;
  status: UserStatus;
  /** An ISO 8601 time. */
  created_at: string;
  /** Whether a password was ever set: without one there is nothing to log in with. */
  has_password: boolean;
  /** An ISO 8601 time; null for someone who never logged in. */
  last_login_at: string | null;
}

/** An address just given to a user, and the one-time link to set its password. */
export interface AddressAdded extends Invitation {
  /** What became of the mail with the link. */
  mail: "sent" | "failed" | "not_configured";
}

/** A new account and the one-time link to set its password. */
export interface Invitation {
  user: UserSummary;
  link: string;
}

/** A refusal a page can explain to the visitor. */
export class ApiError extends Error {
  constructor(
    readonly status: number,
    /** The server's code for why, when it gives one. */
    readonly reason: string | null,
    /** Why a password was refused: the code that comes with `weak_password`. */
    readonly weakness: string | null = null,
    /** The module that stopped a deletion: what comes with `module_failed`. */
    readonly module: string | null = null,
  ) {
    super(`${status} ${reason ?? "without a reason"}`);
    this.name = "ApiError";
  }
}

/** The statuses that say something about what was asked. */
const refusals = new Set([400, 401, 403, 404, 409, 413, 415, 422, 429]);

async function failure(response: Response): Promise<Error> {
  if (!refusals.has(response.status)) {
    return new Error(`the server answered ${response.status}`);
  }
  // Not every refusal has a JSON body
  const body = (await response.json().catch(() => null)) as {
    reason?: string;
    weakness?: string;
    module?: string;
  } | null;
  return new ApiError(
    response.status,
    body?.reason ?? null,
    body?.weakness ?? null,
    body?.module ?? null,
  );
}

export interface Client {
  /** Every tile the visitor may see, with its state. */
  panel(): Promise<Panel>;
  /** The colours an admin chose; for visitors too. */
  theme(): Promise<Theme>;
  /** For admins. */
  updateTheme(change: ThemeChange): Promise<void>;
  /** Whether there are colours from before the last change to bring back; for admins. */
  canUndoTheme(): Promise<boolean>;
  /** Brings them back, which is a change that can be undone too; for admins. */
  undoTheme(): Promise<void>;
  /** For admins. */
  settings(): Promise<Settings>;
  /**
   * What is left out stays as it is. Refused with `timezone_unknown` for a name not in
   * the tz database, and with `language_unknown`.
   */
  updateSettings(change: SettingsChange): Promise<void>;
  /** For admins, as are the two below. */
  mailSettings(): Promise<MailSettings>;
  /** Refused with a reason that begins with `mail_`. */
  updateMailSettings(change: MailSettingsChange): Promise<void>;
  /** Sends a test mail to oneself, by the settings in force. */
  sendTestMail(): Promise<MailTest>;
  /** For admins, as is the one below. */
  mcpSettings(): Promise<McpSettings>;
  updateMcpSettings(change: McpSettingsChange): Promise<void>;
  /** A PNG, WebP or JPEG of at most 1 MB, in the place of the logo. For admins. */
  uploadLogo(file: Blob): Promise<void>;
  /** Back to skali's default logo. For admins. */
  removeLogo(): Promise<void>;
  /** A PNG, WebP or JPEG of at most 2 MB, in the place of the background image. For admins. */
  uploadBackgroundImage(file: Blob): Promise<void>;
  /** Which leaves the background plain. For admins. */
  removeBackgroundImage(): Promise<void>;
  /** Reads from a module: `path` is the route's, under `/api/modules/<id>`. */
  readModule<T>(moduleId: string, path: string): Promise<T>;
  /** Writes to a module; `path` as for `readModule`. */
  writeModule(
    moduleId: string,
    method: "POST" | "PUT" | "DELETE",
    path: string,
    body?: unknown,
  ): Promise<void>;
  /** A POST to a module whose answer says what happened; `path` as for `readModule`. */
  postModule<T>(moduleId: string, path: string, body: unknown): Promise<T>;
  /** The same for a PUT. */
  putModule<T>(moduleId: string, path: string, body: unknown): Promise<T>;
  /**
   * Sends a file as it is to a module's route, such as one to be converted,
   * and gives the answer; `path` as for `readModule`.
   */
  sendFile<T>(moduleId: string, path: string, file: Blob): Promise<T>;
  /** The logged-in user, or null for a visitor. */
  me(): Promise<User | null>;
  /** Starts a session that stays logged in (ADR 0002). */
  login(email: string, password: string): Promise<User>;
  logout(): Promise<void>;
  /** Sets a password with the secret of an invitation, setup or reset link. */
  redeemLink(secret: string, password: string): Promise<void>;
  /** Changes the logged-in user's password; this session stays logged in. */
  changePassword(current: string, password: string): Promise<void>;
  /** Every tile of the build, the switched-off ones too. For admins, as is the one below. */
  listAdminTiles(): Promise<AdminTile[]>;
  changeTile(id: string, change: TileChange): Promise<void>;
  /** Lets a group, a user, all logged-in users or anyone use a tile. For admins. */
  grantTile(id: string, grant: Grant): Promise<void>;
  /** Takes such a grant away again. For admins. */
  revokeTile(id: string, grant: Grant): Promise<void>;
  /** Every account, by email. For admins. */
  listUsers(): Promise<UserSummary[]>;
  /** The tiles the grants give one user, and why. For admins. */
  userTiles(id: number): Promise<UserTileList>;
  /** Adds an account; a name left out is taken from the email. For admins. */
  inviteUser(invite: { email: string; name?: string }): Promise<Invitation>;
  /** A new one-time link to set the user's password; an earlier one stops working. For admins. */
  /** A user with a name and no email address. */
  registerUser(name: string): Promise<UserSummary>;
  /** Adds the address of a registered user, or corrects that of an invited one. */
  addAddress(id: number, email: string): Promise<AddressAdded>;
  /** Takes the address from an invited user, who is then registered. */
  removeAddress(id: number): Promise<void>;
  passwordLink(id: number): Promise<{ link: string }>;
  /** Shuts the account out and ends its sessions. For admins, as are the five below. */
  disableUser(id: number): Promise<void>;
  enableUser(id: number): Promise<void>;
  /** Ends every session of the user. */
  logoutEverywhere(id: number): Promise<void>;
  makeAdmin(id: number): Promise<void>;
  /** Refused with `last_admin` if it would leave no active admin. */
  unmakeAdmin(id: number): Promise<void>;
  /** Erases the account for good. Refused with `own_account` or `last_admin`. */
  deleteUser(id: number): Promise<void>;
  /** Every group, by name. For admins, as are the five below. */
  listGroups(): Promise<Group[]>;
  /** A title left out is the name. */
  createGroup(group: { name: string; title?: string }): Promise<void>;
  /** Changes the name only. */
  renameGroup(name: string, newName: string): Promise<void>;
  deleteGroup(name: string): Promise<void>;
  addMember(groupName: string, userId: number): Promise<void>;
  removeMember(groupName: string, userId: number): Promise<void>;
}

/**
 * `onSessionEnded` is called when a request is refused because there is no
 * session any more. A failed login, `me` and `logout` do not count.
 * `onNotPermitted` is called when a read is refused because the user may not
 * see it; a refused write is left to the page that made it.
 */
export function createClient(
  fetch: typeof globalThis.fetch,
  onSessionEnded: () => void = () => {},
  onNotPermitted: () => void = () => {},
): Client {
  async function refused(response: Response): Promise<Error> {
    const error = await failure(response);
    // A failed login is a 401 too, but says nothing about a session
    if (response.status === 401 && (error as ApiError).reason !== "invalid_credentials") {
      onSessionEnded();
    }
    return error;
  }

  async function get<T>(path: string): Promise<T> {
    const response = await fetch(path);
    if (!response.ok) {
      if (response.status === 403) {
        onNotPermitted();
      }
      throw await refused(response);
    }
    return (await response.json()) as T;
  }

  // Every write goes through here. The browser sends the Origin header of a
  // same-origin write, which the server checks against its public URL, so
  // there is no CSRF token.
  async function send(
    path: string,
    body?: unknown,
    refusal = refused,
    method = "POST",
  ): Promise<Response> {
    const response = await fetch(path, {
      method,
      mode: "same-origin",
      credentials: "same-origin",
      // A file goes as it is, with the content type the browser gives it
      ...(body instanceof Blob
        ? { body }
        : body !== undefined && {
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify(body),
          }),
    });
    if (!response.ok) {
      throw await refusal(response);
    }
    return response;
  }

  /** A write whose answer says nothing more. */
  async function write(...request: Parameters<typeof send>): Promise<void> {
    await send(...request);
  }

  async function me(): Promise<User | null> {
    const response = await fetch("/api/me");
    if (response.status === 401) {
      return null;
    }
    if (!response.ok) {
      throw await failure(response);
    }
    return (await response.json()) as User;
  }

  const grantsPath = (id: string) => `/api/admin/tiles/${encodeURIComponent(id)}/grants`;

  /** Where one grant is revoked. */
  function grantPath(id: string, grant: Grant): string {
    if (typeof grant === "string") {
      return `${grantsPath(id)}/${grant}`;
    }
    return "group" in grant
      ? `${grantsPath(id)}/group/${encodeURIComponent(grant.group)}`
      : `${grantsPath(id)}/user/${encodeURIComponent(grant.user)}`;
  }

  const userPath = (id: number) => `/api/admin/users/${encodeURIComponent(id)}`;

  const groupPath = (name: string) => `/api/admin/groups/${encodeURIComponent(name)}`;

  const memberPath = (name: string, userId: number) =>
    `${groupPath(name)}/members/${encodeURIComponent(userId)}`;

  const modulePath = (moduleId: string, path: string) =>
    `/api/modules/${encodeURIComponent(moduleId)}${path}`;

  return {
    panel: () => get<Panel>("/api/panel"),
    theme: () => get<Theme>("/api/theme"),
    settings: () => get<Settings>("/api/admin/settings"),
    updateSettings: (change) => write("/api/admin/settings", change, refused, "PUT"),
    mailSettings: () => get<MailSettings>("/api/admin/mail"),
    updateMailSettings: (change) => write("/api/admin/mail", change, refused, "PUT"),
    sendTestMail: async () => (await (await send("/api/admin/mail/test")).json()) as MailTest,
    mcpSettings: () => get<McpSettings>("/api/admin/mcp"),
    updateMcpSettings: (change) => write("/api/admin/mcp", change, refused, "PATCH"),
    updateTheme: (change) => write("/api/admin/theme", change, refused, "PATCH"),
    canUndoTheme: async () =>
      (await get<{ available: boolean }>("/api/admin/theme/undo")).available,
    undoTheme: () => write("/api/admin/theme/undo", undefined, refused),
    uploadLogo: (file) => write("/api/admin/theme/logo", file, refused, "PUT"),
    removeLogo: () => write("/api/admin/theme/logo", undefined, refused, "DELETE"),
    uploadBackgroundImage: (file) =>
      write("/api/admin/theme/background-image", file, refused, "PUT"),
    removeBackgroundImage: () =>
      write("/api/admin/theme/background-image", undefined, refused, "DELETE"),
    readModule: <T>(moduleId: string, path: string) => get<T>(modulePath(moduleId, path)),
    writeModule: (moduleId, method, path, body) =>
      write(modulePath(moduleId, path), body, refused, method),
    postModule: async <T>(moduleId: string, path: string, body: unknown) =>
      (await (await send(modulePath(moduleId, path), body)).json()) as T,
    putModule: async <T>(moduleId: string, path: string, body: unknown) =>
      (await (await send(modulePath(moduleId, path), body, refused, "PUT")).json()) as T,
    sendFile: async <T>(moduleId: string, path: string, file: Blob) =>
      (await (await send(modulePath(moduleId, path), file)).json()) as T,
    me,
    async login(email, password) {
      await write("/api/auth/login", { email, password, stay_logged_in: true });
      const user = await me();
      if (user === null) {
        throw new Error("logged in, but the session was not kept");
      }
      return user;
    },
    // Logging out of an ended session is not a reason to log in again
    logout: () => write("/api/auth/logout", undefined, failure),
    redeemLink: (secret, password) => write("/api/auth/links/redeem", { secret, password }),
    changePassword: (current, password) => write("/api/me/password", { current, new: password }),
    listAdminTiles: async () => (await get<{ tiles: AdminTile[] }>("/api/admin/tiles")).tiles,
    changeTile: (id, change) =>
      write(`/api/admin/tiles/${encodeURIComponent(id)}`, change, refused, "PATCH"),
    grantTile: (id, grant) =>
      write(
        grantsPath(id),
        typeof grant === "string"
          ? { kind: grant }
          : { kind: "group" in grant ? "group" : "user", ...grant },
      ),
    revokeTile: (id, grant) => write(grantPath(id, grant), undefined, refused, "DELETE"),
    listUsers: async () => (await get<{ users: UserSummary[] }>("/api/admin/users")).users,
    userTiles: (id) => get<UserTileList>(`${userPath(id)}/tiles`),
    inviteUser: async (invite) =>
      (await (await send("/api/admin/users", invite)).json()) as Invitation,
    registerUser: async (name) =>
      (
        (await (await send("/api/admin/users/registered", { name })).json()) as {
          user: UserSummary;
        }
      ).user,
    addAddress: async (id, email) =>
      (await (
        await send(`${userPath(id)}/email`, { email }, refused, "PUT")
      ).json()) as AddressAdded,
    removeAddress: (id) => write(`${userPath(id)}/email`, undefined, refused, "DELETE"),
    passwordLink: async (id) =>
      (await (await send(`${userPath(id)}/password-link`)).json()) as { link: string },
    disableUser: (id) => write(`${userPath(id)}/disable`),
    enableUser: (id) => write(`${userPath(id)}/enable`),
    logoutEverywhere: (id) => write(`${userPath(id)}/logout-everywhere`),
    makeAdmin: (id) => write(`${userPath(id)}/admin`),
    unmakeAdmin: (id) => write(`${userPath(id)}/admin`, undefined, refused, "DELETE"),
    deleteUser: (id) => write(userPath(id), undefined, refused, "DELETE"),
    listGroups: async () => (await get<{ groups: Group[] }>("/api/admin/groups")).groups,
    createGroup: (group) => write("/api/admin/groups", group),
    renameGroup: (name, newName) => write(groupPath(name), { name: newName }, refused, "PATCH"),
    deleteGroup: (name) => write(groupPath(name), undefined, refused, "DELETE"),
    addMember: (name, userId) => write(memberPath(name, userId), undefined, refused, "PUT"),
    removeMember: (name, userId) => write(memberPath(name, userId), undefined, refused, "DELETE"),
  };
}
