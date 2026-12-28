// The browser part of `walkthrough.py`: people of Harbor Lane Studio use `leave` 2.0 and
// `rooms` 1.0 in the generated Web UI, and every step is photographed.
//
//   NODE_PATH=… node verify/demo/walkthrough.mjs INFO.json OUT.json SHOTS
//
// `walkthrough.py` starts the Server and writes INFO.json. The steps are those of the
// browser scenarios (`verify/scenarios/web/lib.mjs`, `leave.mjs`): a person acts by the
// labels the pages show. The pictures are taken at a device scale factor of 2, so the
// contexts are opened here; a `Person` of lib.mjs is made around each page.
//
// A picture is written by `snap(person, name, section, who, title, caption)`; the texts
// are Chinese, for the owner, and say what the picture shows. They name values of this
// run — the clock, the people and the slots are fixed, so every run shows the same.

import { createRequire } from "node:module";
import { writeFileSync } from "node:fs";
import { Person, info } from "../scenarios/web/lib.mjs";
import * as leave from "../scenarios/web/leave.mjs";

const require = createRequire(import.meta.url);
const { chromium } = require("playwright");

const [, , , outFile, shots] = process.argv;
const browser = await chromium.launch();
const captions = [];
const problems = [];
const day = info.day;
const next = "2027-03-02";

const employee = (name) => info.employees.find((e) => e.name === name);
const S = { in: "登录", leave: "请假", rooms: "会议室", both: "两个系统一起用", admin: "管理员" };

/** A browser of a person, on the sign-in page with the name and the password typed. */
async function arrive(who) {
  const context = await browser.newContext({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2 });
  const page = await context.newPage();
  const p = new Person(who, page, context);
  page.on("console", (m) => {
    if (m.type() === "error" && !/\b(403|404|409|422)\b/.test(m.text())) problems.push(`${who.username}: console: ${m.text()}`);
  });
  page.on("pageerror", (e) => problems.push(`${who.username}: page: ${e.message}`));
  page.on("response", async (r) => {
    const url = new URL(r.url());
    if (!url.pathname.startsWith("/api/v1/")) return;
    p.answers.push({ path: url.pathname + url.search, status: r.status(), body: await r.json().catch(() => null) });
  });
  await page.goto(info.url);
  await page.getByLabel("Username").fill(who.username);
  await page.getByLabel("Password").fill(who.password);
  return p;
}

async function enter(p) {
  await p.page.getByRole("button", { name: "Sign in" }).click();
  await p.page.getByRole("heading", { name: "Inbox", level: 1 }).waitFor();
  await p.page.getByRole("navigation").getByRole("link", { name: /^Inbox/ }).waitFor();
  await p.settle();
  return p;
}

const signIn = async (name) => enter(await arrive(employee(name)));

/** Take a picture of the page of a person: the whole page, or what the window shows. */
async function snap(p, name, section, who, title, caption, { window = false } = {}) {
  const file = `${String(captions.length + 1).padStart(2, "0")}-${name}.png`;
  await p.page.waitForTimeout(300);
  await p.page.screenshot({ path: `${shots}/${file}`, fullPage: !window });
  captions.push({ file, section, who, title_zh: title, caption_zh: caption });
  console.log(`   ${file}  ${title}`);
}

/** The form of the action Book of a room, filled in. */
async function bookForm(p, room, date, from, to, title) {
  await p.openClass("Room");
  await p.openRow(room);
  await p.action("Book");
  await p.fill("Title", title);
  await p.fill("Start", `${date}T${from}`);
  await p.fill("End", `${date}T${to}`);
  await p.checked();
}

/** Send the form of a port by its submit button, whatever the action is called. */
async function submit(p) {
  const done = p.page.waitForResponse((r) => r.request().method() === "POST" && /\/execute$/.test(new URL(r.url()).pathname));
  await p.page.locator("form button[type=submit]").click();
  const r = await done;
  await p.settle();
  return { status: r.status(), body: await r.json().catch(() => null) };
}

async function openResult(p) {
  await p.page.getByRole("link", { name: "Open the result" }).click();
  await p.page.locator("#detail-title").waitFor();
  await p.settle();
  return new URL(p.page.url()).hash.split("/")[2];
}

/** The page of a booking once the workflow of its approval has acted on the decision. */
async function decided(p, id) {
  await p.openObject(id);
  for (let i = 0; i < 40 && (await p.status()) === "pending"; i += 1) {
    await p.page.waitForTimeout(500);
    await p.page.reload();
    await p.openObject(id);
  }
}

function expect(ok, what, detail) {
  if (!ok) throw new Error(`${what}: ${JSON.stringify(detail ?? null).slice(0, 800)}`);
}

// ---- 登录 ------------------------------------------------------------------------------------
console.log("-- sign-in");
const WHO_HUGO = "员工 Hugo Martin（销售部，只有请假系统的角色）";
const WHO_FARID = "销售部经理 Farid Haddad（Hugo 的直属上级）";
const hugo = await arrive(employee("Hugo Martin"));
await snap(hugo, "sign-in", S.in, WHO_HUGO, "登录页",
  "打开系统先看到登录页。Hugo Martin 输入自己的用户名 e08 和密码，点 Sign in。每个人都用自己的账号登录，系统据此决定他能看到什么。");
await enter(hugo);
await snap(hugo, "home-leave-only", S.in, WHO_HUGO, "登录后的首页",
  "登录后先到收件箱（Inbox），现在是空的：Nothing waits for you。右上角是姓名和角色 leave.employee；左边的导航只有请假系统的五类记录（Department、Employee、Leave request、Leave approval step、Leave type），没有会议室。");

// ---- 请假 ------------------------------------------------------------------------------------
console.log("-- leave");
await leave.employee(hugo, "Hugo Martin");
await snap(hugo, "leave-own-record", S.leave, WHO_HUGO, "自己的员工记录",
  "Hugo 点 Employee，打开自己的记录：编号 E08，部门 Sales。上方三个按钮是他能做的事：Approvers（看审批人）、Balance（查余额）、Request（请假）。");
const before = await leave.balance(hugo, "annual", "Hugo Martin");
expect(before.balance === 16, "the balance of Hugo Martin before the request", before);
await snap(hugo, "leave-balance-before", S.leave, WHO_HUGO, "请假前先查年假余额",
  "点 Balance，假别填 annual（年假）：余额 Balance 是 16 天（去年结转 1 天 + 今年发放 15 天），Reserved（已被待批申请占用）是 0。");
await leave.employee(hugo, "Hugo Martin");
await hugo.action("Request");
await leave.fillRequest(hugo, { type: "annual", from: "2027-03-10", to: "2027-03-11", reason: "Vacation" });
await snap(hugo, "leave-form-filled", S.leave, WHO_HUGO, "填请假申请表",
  "点 Request 出现申请表。Hugo 填：假别 annual，第一天 2027-03-10，最后一天 2027-03-11，原因选 Vacation。带红色星号的是必填项，每个输入框下面有一行说明。");
const sent = await hugo.send("Request");
expect(sent.status === 200, "the request of Hugo Martin", sent);
await snap(hugo, "leave-submitted", S.leave, WHO_HUGO, "提交成功",
  "点 Request 提交，页面显示 Done.。可以点 Open the result 打开刚生成的申请单，或回到自己的记录、收件箱。");
const requestId = await openResult(hugo);
const slug = (await hugo.page.locator("#detail-title").innerText()).trim();
await snap(hugo, "leave-request-pending", S.leave, WHO_HUGO, "申请单：待审批",
  "申请单 e08-1，状态 Pending（待审批）：年假，3 月 10 日到 11 日，系统算出 2 个工作日（Days 2），原因 Vacation。当前审批人是他的经理 Farid Haddad，应在 3 月 3 日前处理（Due on）。他自己还可以点 Withdraw 撤回。");
await hugo.inbox();
await snap(hugo, "leave-requester-inbox", S.leave, WHO_HUGO, "申请人的收件箱",
  "Hugo 的收件箱多了一栏“Your requests that wait for a decision (1)”：他提交的 e08-1 正在等 Farid Haddad 审批。他这里只有 Withdraw（撤回）和 History，没有批准按钮——不能自己批自己。");

const farid = await signIn("Farid Haddad");
await farid.inbox();
await snap(farid, "leave-manager-inbox", S.leave, WHO_FARID, "经理的收件箱",
  "经理 Farid Haddad 登录，Inbox 旁出现数字 1，“Waiting for your approval (1)”里就是 Hugo Martin 的请假 e08-1。他可以 Approve（批准）、Reject（拒绝）、Reassign（转给别人）或看 History。");
// Reject asks before it acts (DEC-135); Approve acts at once
await farid.item(slug).getByRole("button", { name: "Reject", exact: true }).click();
await farid.item(slug).locator(".decide .confirm").waitFor();
await farid.settle();
await snap(farid, "leave-manager-reject-question", S.leave, WHO_FARID, "拒绝之前会先问一句",
  "如果点 Reject，系统不会马上执行，而是先问：“Reject e08-1? This is its action Decline; it cannot be undone.”（拒绝不可撤销）。再点一次 Reject 才生效；这里 Farid 点 Back 退回。批准（Approve）没有这一步确认，点了就生效。");
await farid.item(slug).locator(".decide").getByRole("button", { name: "Back", exact: true }).click();
const ok = await farid.decide(slug, "Approve");
expect(ok.status === 200, "the approval of Farid Haddad", ok);
await snap(farid, "leave-manager-approved", S.leave, WHO_FARID, "点 Approve 批准",
  "Farid 点 Approve，页面顶部显示绿色的 Approved.，收件箱清空，Inbox 旁的数字也消失了。");
await farid.close();

await hugo.openObject(requestId);
expect((await hugo.status()) === "approved", "the request is approved", await hugo.status());
await snap(hugo, "leave-request-approved", S.leave, WHO_HUGO, "申请单：已批准",
  "Hugo 再打开申请单 e08-1，状态已变成 Approved，Decided on 是 3 月 1 日，不再有当前审批人。Deduction 一栏是扣假的两条台账记录（他本人无权查看，所以只显示“not visible”和编号尾巴）。");
await hugo.history();
await snap(hugo, "leave-request-history", S.leave, WHO_HUGO, "申请单的历史",
  "点右上角 History 看这张单子的全部经过：先是 Created by Hugo Martin（状态 Pending），然后状态从 Pending 变为 Approved，绿色字写明 Approved by Farid Haddad，并列出每个字段改之前和改之后的值。");
const after = await leave.balance(hugo, "annual", "Hugo Martin");
expect(after.balance === 14, "the balance of Hugo Martin after the approval", after);
await snap(hugo, "leave-balance-after", S.leave, WHO_HUGO, "批准后再查余额",
  "再查一次年假余额：从 16 天变成 14 天，正好扣掉批准的 2 天。");
await hugo.close();

// ---- 会议室 ----------------------------------------------------------------------------------
console.log("-- rooms");
const WHO_CHEN = "员工 Chen Wei（工程部，有请假和会议室两个角色）";
const WHO_DANA = "员工 Dana Okafor（工程部）";
const WHO_GRACE = "员工 Grace Kim（销售部）";
const WHO_INES = "Ines Moreau（Boardroom 的会议室管理人）";
const chen = await signIn("Chen Wei");
await chen.openClass("Room");
await snap(chen, "rooms-list", S.rooms, WHO_CHEN, "会议室列表",
  "Chen Wei 的角色是 leave.employee 和 rooms.user，所以导航里请假和会议室的记录都有。点 Room 看到三间会议室：Atlas（4 座）和 Birch（8 座）不需要审批；Boardroom（16 座）需要审批，管理人是 Ines Moreau。");
await chen.openRow("Atlas");
await snap(chen, "rooms-atlas", S.rooms, WHO_CHEN, "会议室 Atlas",
  "打开 Atlas：4 个座位，不需要审批（Requires approval: No）。可以点 Book 预订，或点 Calendar 看这间会议室的日历。");
await bookForm(chen, "Atlas", day, "14:00", "15:00", "Sprint planning");
await snap(chen, "rooms-book-form", S.rooms, WHO_CHEN, "预订表单",
  "点 Book 出现预订表单。Chen 填标题 Sprint planning，开始和结束用日期时间控件选：2027-03-01 下午 2:00 到 3:00。说明文字提示时间按 UTC 计，必须是 15 分钟的整数倍。");
let r = await chen.send("Book");
expect(r.status === 200 && r.body?.result?.state === "confirmed", "the booking of Atlas", r);
const sprint = r.body.result.booking;
await snap(chen, "rooms-book-confirmed", S.rooms, WHO_CHEN, "预订成功，立即确认",
  "提交后显示 Done. 和预订结果：会议室 Atlas，3 月 1 日 02:00 PM 到 03:00 PM（UTC），申请人 Chen Wei，状态 confirmed。Atlas 不需要审批，所以马上确认，Decider（审批人）为空。");

const dana = await signIn("Dana Okafor");
await bookForm(dana, "Atlas", day, "14:30", "15:30", "Retrospective");
r = await dana.send("Book");
expect(r.status === 422 || r.status === 409, "the overlapping booking is refused", r);
await snap(dana, "rooms-book-refused", S.rooms, WHO_DANA, "时间冲突，被拒绝",
  "Dana Okafor 想订同一间 Atlas 的 2:30 到 3:30，和 Chen 的预订重叠。系统拒绝，开始和结束两个时间框变红，下面写着 room_occupied: a booking that holds its slot is in the way（该时段已被占用）。表单留在原处，改个时间可以再提交。");

const grace = await signIn("Grace Kim");
await bookForm(grace, "Boardroom", day, "15:00", "17:00", "Client workshop");
r = await grace.send("Book");
expect(r.status === 200 && r.body?.result?.state === "pending", "the booking of the Boardroom", r);
const workshop = r.body.result.booking;
await snap(grace, "rooms-boardroom-pending", S.rooms, WHO_GRACE, "预订 Boardroom：等待审批",
  "Grace Kim 预订需要审批的 Boardroom，3 月 1 日下午 3:00 到 5:00，标题 Client workshop。结果状态是 pending（待定），Decider 一栏显示由 Ines Moreau 决定。");

const ines = await signIn("Ines Moreau");
await ines.inbox();
await snap(ines, "rooms-manager-inbox", S.rooms, WHO_INES, "会议室管理人的收件箱",
  "Ines Moreau 登录，收件箱里有一条待她决定的事（Booking decision）：Grace Kim 申请的 Client workshop，指派给 Ines Moreau。按钮和请假审批一样：Approve、Reject、Reassign、History。");
r = await ines.decide("Client workshop", "Approve");
expect(r.status === 200, "the approval of Ines Moreau", r);
await snap(ines, "rooms-manager-approved", S.rooms, WHO_INES, "批准预订",
  "Ines 点 Approve，页面显示 Approved.，收件箱清空。");
await decided(grace, workshop);
expect((await grace.status()) === "confirmed", "the booking of the Boardroom is confirmed", await grace.status());
await snap(grace, "rooms-boardroom-confirmed", S.rooms, WHO_GRACE, "预订单：已确认",
  "Grace 打开自己的预订单 Client workshop，状态已是 Confirmed：Boardroom，3 月 1 日 03:00 PM 到 05:00 PM。她可以 Cancel（取消）或 Move（改时间）；Reject 是灰的，那是管理人才能用的。");
await grace.history();
await snap(grace, "rooms-booking-history", S.rooms, WHO_GRACE, "预订单的历史",
  "预订单的历史有两步：Created by Grace Kim（Pending），然后 Pending 变为 Confirmed，绿色字写明 Approved by Ines Moreau。");
await grace.close();

await chen.openClass("Rooms policy");
await chen.openRow();
await chen.action("Calendar");
await snap(chen, "rooms-calendar-form", S.rooms, WHO_CHEN, "日历：选日期范围",
  "Chen 从 Rooms policy 点 Calendar 查所有会议室的日历。起止日期已经自动填成今天（系统时钟是 2027-03-01），直接点 Calendar 就行；右边可以选是否把已结束（拒绝、取消、过期）的预订也列出来。");
r = await chen.send("Calendar");
await chen.page.getByRole("main").locator(".records table").waitFor();
await snap(chen, "rooms-calendar", S.rooms, WHO_CHEN, "今天所有会议室的日历",
  "日历是一张表，按开始时间排：10:00 Birch 的 Design review（Dana Okafor）、11:00 Atlas 的 Customer call（Grace Kim）、下午 2:00 Atlas 的 Sprint planning（Chen Wei）、下午 3:00 Boardroom 的 Client workshop（Grace Kim），都是 Confirmed。时间带小时和分钟，申请人显示姓名，标题是链接，点开就是那张预订单。");

await chen.openObject(sprint);
await chen.action("Move");
await chen.fill("Start", `${day}T15:30`);
await chen.fill("End", `${day}T16:30`);
await chen.checked();
await snap(chen, "rooms-move-form", S.rooms, WHO_CHEN, "改时间（Move）",
  "Chen 打开自己的 Sprint planning，点 Move 改时间：新的时段填下午 3:30 到 4:30。");
r = await chen.send("Move");
expect(r.status === 200, "the move of the booking", r);
await chen.openObject(sprint);
await snap(chen, "rooms-moved", S.rooms, WHO_CHEN, "改好时间的预订单",
  "预订单 Sprint planning 的时间已变成 03:30 PM 到 04:30 PM，仍然是 Confirmed（Atlas 不需要审批，改时间也不用再批）。");

const review = info.rooms.seeded.find((b) => b.title === "Design review").booking;
await dana.openObject(review);
await dana.action("Cancel");
await dana.fill("Reason", "Moved to Thursday");
await dana.checked();
await snap(dana, "rooms-cancel-form", S.rooms, WHO_DANA, "取消预订（Cancel）",
  "Dana 打开自己在 Birch 的 Design review，点 Cancel。表单里可以写原因，她写 Moved to Thursday；蓝色的 Cancel 是确认取消，Back 是不取消、返回。");
r = await submit(dana);
expect(r.status === 200, "the cancellation", r);
await dana.openObject(review);
await snap(dana, "rooms-cancelled", S.rooms, WHO_DANA, "已取消的预订单",
  "预订单状态变成 Cancelled，下面记着原因 Moved to Thursday 和取消人 Dana Okafor。三个操作按钮全部变灰：已取消的预订不能再改，这个时段也重新空出来了。");
await dana.close();

// ---- 两个系统一起用 --------------------------------------------------------------------------
console.log("-- both");
const WHO_BOTH = "Ines Moreau（请假系统里是 Jonas Berg 的上级，会议室系统里是 Boardroom 的管理人）";
// two things for her to decide: a leave request of Jonas Berg, and a booking of the Boardroom
const jonas = await signIn("Jonas Berg");
await leave.employee(jonas, "Jonas Berg");
await jonas.action("Request");
const asked = await leave.request(jonas, { type: "annual", from: "2027-03-18", to: "2027-03-19" });
expect(asked.status === 200 && asked.state === "pending", "the request of Jonas Berg", asked);
await bookForm(chen, "Boardroom", next, "10:00", "11:30", "Quarter review");
r = await chen.send("Book");
expect(r.status === 200 && r.body?.result?.state === "pending", "the booking of the Boardroom by Chen Wei", r);
const quarter = r.body.result.booking;

const box = await ines.inbox();
expect(box.badge === 2, "two items wait for Ines Moreau", box);
await snap(ines, "both-one-inbox", S.both, WHO_BOTH, "一个收件箱，两个系统的待办",
  "这时 Jonas Berg 提交了请假 e10-1，Chen Wei 订了明天的 Boardroom（Quarter review）。Ines 的同一个收件箱里两件事排在一起：一条是请假审批（Leave approval step，申请单 e10-1），一条是会议室预订的决定（Booking decision，Quarter review），Inbox 旁的数字是 2。左边导航同时有请假和会议室两套记录。");
await ines.openClass("Leave request");
await snap(ines, "both-leave-list", S.both, WHO_BOTH, "同一次登录里看请假单",
  "不用换账号，点 Leave request：她能看到要她审批的 e10-1（年假，3 月 18 日到 19 日，2 天，Pending）。Employee 一栏显示“not visible”，因为她只有权看这张申请单，无权看 Jonas 的员工记录。");
await ines.openClass("Booking");
await snap(ines, "both-booking-list", S.both, WHO_BOTH, "同一次登录里看会议室预订",
  "再点 Booking，就是会议室的预订列表，共 5 条（Design review、Quarter review、Customer call、Sprint planning、Client workshop），每条有会议室、申请人和起止时间。列比较多，表格右边超出了页面，要横向滚动才能看到状态一列。");
await ines.inbox();
r = await ines.decide("Quarter review", "Approve");
expect(r.status === 200, "the approval of the booking", r);
r = await ines.decide(asked.slug, "Approve");
expect(r.status === 200, "the approval of the leave request", r);
await snap(ines, "both-inbox-done", S.both, WHO_BOTH, "两件都批完",
  "Ines 在收件箱里先批了会议室预订，再批了请假，两次都是点 Approve。页面显示 Approved.，收件箱清空——两个系统的审批在同一个地方、用同一种方式完成。");
await ines.close();
await decided(chen, quarter);
await chen.close();

// ---- 管理员 ----------------------------------------------------------------------------------
console.log("-- admin");
const WHO_JONAS = "会议室管理员 Jonas Berg（角色 rooms.admin，同时是人事 leave.hr）";
await jonas.openClass("Rooms policy");
await jonas.openRow();
await snap(jonas, "admin-rooms-policy", S.admin, WHO_JONAS, "会议室规则页（管理员）",
  "Jonas Berg 的角色是 leave.hr 和 rooms.admin。他打开 Rooms policy，这里写着会议室管理员是 Jonas Berg，并且比普通员工多出两个按钮：Add room（新增会议室）和 Set administrator（指定管理员）。因为他是人事，左边导航里请假的记录也比别人多（Leave action、Leave policy、Leave year）。");
await jonas.action("Add room");
await jonas.fill("Name", "Cedar");
await jonas.fill("Capacity", 6);
await jonas.choose("Requires approval", "Yes");
const manager = jonas.field("Room manager").locator("input").first();
await manager.click();
const list = jonas.page.getByRole("listbox");
await list.getByRole("option", { name: "Dana Okafor", exact: true }).waitFor();
await snap(jonas, "admin-add-room-picker", S.admin, WHO_JONAS, "新增会议室：从名单里选管理人",
  "点 Add room，填名称 Cedar、6 个座位、需要审批选 Yes。Room manager（会议室管理人）不用手输编号：点一下输入框就弹出名单，按姓名排列，可以打字搜索。名单里是有会议室角色的五个人，另外还有两个系统管理账号 Checker 和 admin。", { window: true });
await manager.fill("Dan");
await list.getByRole("option", { name: "Dana Okafor", exact: true }).click();
await list.waitFor({ state: "detached" });
await jonas.checked();
await snap(jonas, "admin-add-room-filled", S.admin, WHO_JONAS, "新增会议室：填好",
  "输入 Dan 后名单只剩 Dana Okafor，选中她，输入框里显示她的姓名。表单填完：Cedar，6 座，需要审批，管理人 Dana Okafor。");
r = await jonas.send("Add room");
expect(r.status === 200, "the room Cedar", r);
await openResult(jonas);
await snap(jonas, "admin-room-added", S.admin, WHO_JONAS, "新会议室 Cedar",
  "提交后打开结果：会议室 Cedar 已建好，状态 Active，6 座，需要审批，管理人 Dana Okafor。管理员在这里还能 Retire（停用）会议室或 Set approval（改审批设置）。");
await jonas.openClass("Room");
await snap(jonas, "admin-room-list", S.admin, WHO_JONAS, "会议室列表里多了 Cedar",
  "回到会议室列表，现在有四间：Atlas、Birch、Boardroom（需要审批，管理人 Ines Moreau）和新加的 Cedar（需要审批，管理人 Dana Okafor）。");
await jonas.close();

const plain = await signIn("Hugo Martin");
await plain.openClass("Leave request");
await snap(plain, "admin-no-rooms-role", S.admin, WHO_HUGO, "没有会议室角色的人",
  "最后回到只有请假角色的 Hugo Martin。他的导航里仍然只有请假的五类记录，没有 Room、Booking、Rooms policy；Leave request 列表里只有他自己的 e08-1（Approved）。");
await plain.page.goto(`${info.url}#/o/${info.rooms.rooms.Atlas}`);
await plain.settle();
await plain.page.waitForTimeout(500);
await snap(plain, "admin-room-not-found", S.admin, WHO_HUGO, "直接输入会议室的地址也打不开",
  "即使 Hugo 在浏览器里直接输入会议室 Atlas 的地址，页面也只显示红字 not found：对没有会议室角色的人，系统表现得就像这条记录不存在。");
await plain.close();

await browser.close();
writeFileSync(`${shots}/captions.json`, `${JSON.stringify(captions, null, 1)}\n`);
writeFileSync(outFile, `${JSON.stringify({ shots: captions.length, problems }, null, 1)}\n`);
if (problems.length) console.log(`console and page errors nobody expected:\n  ${problems.join("\n  ")}`);
process.exit(0);
