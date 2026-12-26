import { test, expect, type Page } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";
import { execFileSync } from "node:child_process";

const button = (page: Page, name: string) =>
  page.getByRole("button", { name, exact: true });
const status = (page: Page) => page.getByRole("status");
const route = "**/api/tenants/north/teams/harbor/seasons/2026/roster";
async function open(page: Page) {
  await page.goto("/");
  await expect(page.getByTestId("count")).toHaveText("2");
  await expect(page.getByRole("listitem")).toHaveCount(2);
  await expect(page.getByText("Theo Voss")).toBeVisible();
}
async function revision(page: Page) {
  return Number((await page.locator(".revision").innerText()).split(" ")[1]);
}
function decide(action: "correct" | "revoke" | "restore", rev: number) {
  const bin = process.env.FJELL_ROSTER_BIN;
  if (!bin || !Number.isInteger(rev) || rev < 1)
    throw new Error("Run scripts/roster.sh.");
  execFileSync(bin, [`--roster-${action}`, String(rev)], { timeout: 15000 });
}

test("offline team sheet, same-count correction and a GraphQL submission", async ({
  page,
  context,
}) => {
  const calls: string[] = [];
  page.on("request", (r) => {
    if (r.url().includes("/api/")) calls.push(r.method());
  });
  await open(page);
  const before = await page.getByRole("listitem").allTextContents();
  const rev = await revision(page);
  await button(page, "Go offline").click();
  await context.setOffline(true);
  await expect(button(page, "Refresh")).toBeDisabled();
  await expect(button(page, "Submit lineup")).toBeDisabled();
  await expect(button(page, "GraphQL")).toBeDisabled();
  decide("correct", rev);
  await expect(page.getByRole("listitem")).toHaveText(before);
  expect(calls).toEqual(["GET"]);
  await context.setOffline(false);
  await button(page, "Reconnect").click();
  await expect(status(page)).toContainText("Same count, different lineup");
  await expect(page.getByTestId("count")).toHaveText("2");
  expect(await page.getByRole("listitem").allTextContents()).not.toEqual(
    before,
  );
  await button(page, "GraphQL").click();
  await button(page, "Submit lineup").click();
  await expect(status(page)).toContainText(`accepted at revision ${rev + 1}`);
  expect(calls).toEqual(["GET", "GET", "POST", "POST"]);
});

test("a stale tab cannot submit even when both lineups have two players", async ({
  page,
}) => {
  await open(page);
  const observed = await revision(page);
  // Hold the reviewed POST in transit until a real owner process commits.
  await page.route(
    route,
    async (request) => {
      expect(request.request().method()).toBe("POST");
      expect(request.request().postDataJSON().expectedRevision).toBe(observed);
      decide("correct", observed);
      await request.continue();
    },
    { times: 1 },
  );
  await button(page, "Submit lineup").click();
  await expect(status(page)).toContainText("Submission conflict");
  await expect(button(page, "Submit lineup")).toBeDisabled();
  await expect(page.getByRole("listitem")).toHaveCount(0);
  await button(page, "Refresh").click();
  await button(page, "Submit lineup").click();
  await expect(status(page)).toContainText("Lineup accepted");
});

test("a denied refresh clears the lineup and only a new grant reopens it", async ({
  page,
}) => {
  await open(page);
  const rev = await revision(page);
  decide("revoke", rev);
  try {
    for (const name of ["GraphQL", "REST", "Refresh"]) {
      await button(page, name).click();
      await expect(button(page, "Refresh")).toBeEnabled();
      await expect(status(page)).toContainText("Access unavailable");
      await expect(page.getByRole("listitem")).toHaveCount(0);
      await expect(button(page, "Submit lineup")).toBeDisabled();
    }
  } finally {
    decide("restore", rev + 1);
  }
  await button(page, "Refresh").click();
  await expect(page.getByRole("listitem")).toHaveCount(2);
});

test("an interrupted acknowledgement never retries by itself", async ({
  page,
}) => {
  await open(page);
  let posts = 0;
  await page.route(route, async (r) => {
    posts++;
    const response = await r.fetch();
    expect(response.ok()).toBeTruthy();
    await r.abort();
  });
  await button(page, "Submit lineup").click();
  await expect(status(page)).toContainText("outcome unknown");
  await expect(button(page, "Submit lineup")).toBeDisabled();
  expect(posts).toBe(1);
  await page.unroute(route);
  await button(page, "Refresh").click();
  await expect(button(page, "Submit lineup")).toBeEnabled();
});

test("responsive keyboard navigation and accessibility", async ({ page }) => {
  await open(page);
  await page.keyboard.press("Tab");
  await expect(button(page, "REST")).toBeFocused();
  for (const width of [1240, 768, 390, 320]) {
    await page.setViewportSize({ width, height: 900 });
    expect(
      await page.evaluate(() => document.documentElement.scrollWidth),
    ).toBeLessThanOrEqual(width);
    const report = await new AxeBuilder({ page }).analyze();
    expect(
      report.violations.map(({ id, nodes }) => [
        id,
        nodes.map((n) => n.target),
      ]),
    ).toEqual([]);
  }
});

test("a write conflict permits a fresh review at the unchanged revision", async ({
  page,
}) => {
  await open(page);
  const rev = await revision(page);
  const initial = await page.getByRole("listitem").allTextContents();
  let posts = 0;
  page.on("request", (request) => {
    if (request.method() === "POST") posts++;
  });
  await page.route(
    route,
    async (r) => {
      expect(r.request().method()).toBe("POST");
      await r.fulfill({ status: 409, json: { code: "CONFLICT" } });
    },
    { times: 1 },
  );
  await button(page, "Submit lineup").click();
  await expect(button(page, "Submit lineup")).toBeDisabled();
  await expect(page.getByRole("listitem")).toHaveCount(0);
  await button(page, "Refresh").click();
  await expect(page.getByRole("listitem")).toHaveText(initial);
  expect(await revision(page)).toBe(rev);
  expect(posts).toBe(1);
  await button(page, "Submit lineup").click();
  await expect(status(page)).toContainText(`accepted at revision ${rev}`);
});

for (const interruption of [
  "direct read",
  "HTTP 503",
  "lost acknowledgement",
] as const) {
  test(`contradictory evidence stays withdrawn after ${interruption}`, async ({
    page,
  }) => {
    await open(page);
    const rev = await revision(page);
    if (interruption !== "direct read") {
      const lost = interruption === "lost acknowledgement";
      await page.route(
        route,
        async (r) => {
          if (lost) {
            const response = await r.fetch();
            expect(response.ok()).toBeTruthy();
            await r.abort();
          } else {
            await r.fulfill({ status: 503, json: { code: "BUSY" } });
          }
        },
        { times: 1 },
      );
      await button(page, lost ? "Submit lineup" : "Refresh").click();
      await expect(status(page)).toContainText(
        lost ? "outcome unknown" : "Could not confirm",
      );
      await expect(button(page, "Submit lineup")).toBeDisabled();
      await expect(page.getByRole("listitem")).toHaveCount(0);
    }
    await page.route(
      route,
      async (r) => {
        const response = await r.fetch();
        const json = await response.json();
        json.players[0].name = "Conflicting projection";
        await r.fulfill({ response, json });
      },
      { times: 1 },
    );
    await button(page, "Refresh").click();
    await expect(button(page, "Refresh")).toBeEnabled();
    expect(await status(page).innerText()).toContain(
      "Conflicting roster evidence",
    );
    await expect(page.getByRole("listitem")).toHaveCount(0);
    await button(page, "Refresh").click();
    await expect(button(page, "Refresh")).toBeEnabled();
    await expect(button(page, "Submit lineup")).toBeDisabled();
    await expect(page.getByRole("listitem")).toHaveCount(0);
    decide("correct", rev);
    await button(page, "Refresh").click();
    await expect(page.getByRole("listitem")).toHaveCount(2);
  });
}
