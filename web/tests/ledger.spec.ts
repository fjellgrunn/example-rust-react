import { test, expect, type Page } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";

const button = (page: Page, name: string) =>
  page.getByRole("button", { name, exact: true });
const category = (page: Page) => page.getByLabel("Category", { exact: true });
const entry = (page: Page, n: number) =>
  page.getByRole("button", { name: new RegExp(`Entry ${n}\\b`) });
async function open(page: Page) {
  await page.goto("/");
  await expect(page.getByText("Local PostgreSQL")).toBeVisible();
  await expect(page.getByText("$324.75", { exact: true })).toBeVisible();
  await expect(
    page.getByRole("heading", { name: "North Pier Books" }),
  ).toBeVisible();
  await expect(entry(page, 0)).toHaveAttribute("aria-pressed", "true");
}
async function select(page: Page, protocol: string) {
  await button(page, protocol).click();
  await expect(button(page, protocol)).toHaveAttribute("aria-pressed", "true");
  await expect(page.locator(".base")).toContainText(protocol);
}
async function update(page: Page, value: string) {
  await category(page).selectOption(value);
  await button(page, "Save").click();
  await expect(page.getByRole("status")).toContainText("Saved via");
  await expect(category(page)).toHaveValue(value);
}
async function accessibility(page: Page) {
  const result = await new AxeBuilder({ page }).analyze();
  expect(
    result.violations.map((v) => [v.id, v.nodes.map((n) => n.target)]),
  ).toEqual([]);
}

test("REST edit, GraphQL read and restore, with a real reload", async ({
  page,
}) => {
  const failed: string[] = [];
  page.on("pageerror", (e) => failed.push(e.message));
  const requests: string[] = [];
  page.on("request", (req) => {
    if (req.url().includes("/api/"))
      requests.push(req.method() + " " + new URL(req.url()).pathname);
  });
  await open(page);
  const original = await category(page).inputValue();
  const changed = original === "travel" ? "books" : "travel";
  await update(page, changed);
  await button(page, "Request").click();
  await expect(page.locator(".route")).toContainText("PATCH");
  await expect(page.locator(".route")).toContainText("/entries/0");
  await expect(
    page.getByRole("region", { name: "Request details" }),
  ).toContainText("expectedRevision");
  await select(page, "GraphQL");
  await expect(page.locator(".route")).toContainText("POST");
  await expect(
    page.getByRole("region", { name: "Request details" }),
  ).toContainText("query Ledger");
  await button(page, "Details").click();
  await expect(category(page)).toHaveValue(changed);
  await update(page, original);
  await button(page, "Response").click();
  await expect(
    page.getByRole("region", { name: "Response JSON" }),
  ).toContainText("recategorize");
  await expect(page.locator("pre")).not.toContainText("privateNote");
  await page.reload();
  await expect(category(page)).toHaveValue(original);
  expect(requests).toContain(
    "PATCH /api/accounts/acct-7/statements/2026-11/entries/0",
  );
  expect(requests.filter((v) => v === "POST /api/graphql")).toHaveLength(2);
  expect(failed).toEqual([]);
});

test("a stale tab cannot win, and recovery reads the new version", async ({
  page,
  context,
}) => {
  await open(page);
  const other = await context.newPage();
  await open(other);
  await select(other, "GraphQL");
  const before = await category(page).inputValue();
  const value = before === "meals" ? "books" : "meals";
  await update(page, value);
  await category(other).selectOption(before === "lodging" ? "maps" : "lodging");
  await button(other, "Save").click();
  await expect(other.getByRole("alert")).toContainText(
    "Another edit was saved first",
  );
  await expect(button(other, "Save")).toBeDisabled();
  await button(other, "Reload").click();
  await expect(category(other)).toHaveValue(value);
  await update(other, before);
  await other.close();
});

test("filter, order, empty state and a different owner-independent reference", async ({
  page,
}) => {
  await open(page);
  await button(page, "Sort newest first").click();
  await expect(page.locator(".line").first()).toContainText("Field Coffee");
  const empty =
    (await category(page).inputValue()) === "other" ? "books" : "other";
  await page.getByLabel("Filter by category").selectOption(empty);
  await expect(
    page.getByText("No matching entries.", { exact: false }),
  ).toBeVisible();
  await button(page, "Clear filter").click();
  await entry(page, 2).click();
  await expect(
    page.getByRole("heading", { name: "Harbor Ferry" }),
  ).toBeVisible();
  await expect(page.locator(".identity ol code")).toHaveText([
    "acct-7",
    "2026-11",
    "2",
  ]);
  await expect(page.locator(".reference")).toContainText("m-10");
  await expect(page.getByRole("button", { name: /Entry [0-9]/ })).toHaveCount(
    7,
  );
});

test("failed or untrusted reads clear the previous view and allow recovery", async ({
  page,
}) => {
  await open(page);
  await page.route(
    "**/api/graphql",
    (route) =>
      route.fulfill({ json: { data: { statement: { privateNote: "leak" } } } }),
    { times: 1 },
  );
  await button(page, "GraphQL").click();
  await expect(page.getByRole("alert")).toContainText("could not be loaded");
  await expect(page.locator("body")).not.toContainText("North Pier Books");
  await expect(page.locator("body")).not.toContainText("leak");
  await button(page, "Reload").click();
  await expect(entry(page, 0)).toBeVisible();
});

test("handles unknown write outcome without automatic replay", async ({
  page,
}) => {
  await open(page);
  let attempts = 0;
  const before = await category(page).inputValue();
  const changed = before === "other" ? "travel" : "other";
  await page.route("**/entries/0", async (route) => {
    attempts++;
    // The database commits, but the browser never receives the response.
    const response = await route.fetch();
    expect(response.status()).toBe(200);
    return route.abort();
  });
  await category(page).selectOption(changed);
  await button(page, "Save").click();
  await expect(page.getByRole("alert")).toContainText("could not be confirmed");
  await expect(button(page, "Save")).toBeDisabled();
  await button(page, "Reload").click();
  await expect(category(page)).toHaveValue(changed);
  expect(attempts).toBe(1);
  await page.unroute("**/entries/0");
  await update(page, before);
});

test("the view reflects the server's label and a closed statement is read-only", async ({
  page,
}) => {
  await page.route("**/api/accounts/*/statements/*", async (route) => {
    const response = await route.fetch();
    const statement = await response.json();
    await route.fulfill({
      json: {
        ...statement,
        account: { ...statement.account, label: "Field" },
        status: "closed",
      },
    });
  });
  await page.goto("/");
  await expect(
    page.getByRole("heading", { name: "Field account" }),
  ).toBeVisible();
  await expect(
    page.getByText("This statement is closed.", { exact: false }),
  ).toBeVisible();
  await expect(category(page)).toBeDisabled();
  await expect(button(page, "Save")).toBeDisabled();
  await expect(entry(page, 0)).toBeVisible();
});

test("keyboard operation, desktop, tablet and phone layouts, axe scans", async ({
  page,
}) => {
  await open(page);
  await accessibility(page);
  await button(page, "GraphQL").focus();
  await page.keyboard.press("Enter");
  await expect(page.locator(".base")).toContainText("GraphQL");
  await button(page, "Request").click();
  await accessibility(page);
  await button(page, "Response").click();
  await accessibility(page);
  await button(page, "Details").click();
  for (const width of [1440, 1024, 851, 768, 651, 600, 390, 320]) {
    await page.setViewportSize({ width, height: 844 });
    expect(
      await page.evaluate(
        () => document.documentElement.scrollWidth - innerWidth,
      ),
    ).toBe(0);
    await entry(page, 2).click();
    await expect(
      page.getByRole("heading", { name: "Harbor Ferry" }),
    ).toBeVisible();
    if (width < 851)
      await expect(page.getByRole("complementary")).toBeInViewport();
    await entry(page, 0).click();
  }
  await accessibility(page);
});

test("the static guide stays in one tab, never calls a backend and resets on reload", async ({
  page,
}) => {
  const calls: string[] = [];
  page.on("request", (req) => {
    if (req.url().includes("/api/") || req.method() !== "GET")
      calls.push(req.url());
  });
  await page.goto("http://127.0.0.1:4318/");
  await expect(page.getByText("Browser demo", { exact: true })).toBeVisible();
  await expect(category(page)).toHaveValue("books");
  await category(page).selectOption("travel");
  await button(page, "Save").click();
  await expect(page.getByRole("status")).toContainText("Updated in this tab");
  await select(page, "GraphQL");
  await expect(category(page)).toHaveValue("travel");
  await button(page, "Request").click();
  await expect(page.locator("pre")).toContainText("query Ledger");
  await button(page, "Response").click();
  await expect(page.locator("pre")).toContainText("North Pier Books");
  await page.reload();
  await expect(category(page)).toHaveValue("books");
  await accessibility(page);
  expect(calls).toEqual([]);
});
