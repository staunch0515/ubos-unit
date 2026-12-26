# 员工清单（A1）—— SCN-601、602、603、605、606、608

姓名：____________　　用户名：____________　　浏览器：____________

- 地址：`https://<域名>/app/`。登录页填 **Username**、**Password**，点 **Sign in**。
- 界面是英文的，本清单里**加粗的英文**就是屏幕上的字。
- 日期表（P1、P2、Q1 … Q8，以及每条申请在系统里的名称，如 `a1-3`）在 `00-overview-zh.md` 第 4 节，由管理员填好发给你。界面的用法见同一文件第 7 节，先读一遍。
- 每天请在北京时间 08:00 之后操作。
- 看到的和清单不一样：不要重试绕过，写进最后的“偏差”栏并截图。
- **Inbox** 里自己条目上的 **Withdraw** 就是撤回申请，和申请页面上的 **Withdraw** 是同一个动作；点了以后先出现一句确认，再点一次才执行，点 **Back** 则不变（见总览第 7 节）。验收步骤里只在第 6 节撤回 Q8，**其他申请不要撤回**。

**怎样查余额：** 导航点 **Employee** → 点自己的名字 → 点 **Balance** → **Leave type** 键入 `annual`（年假）或 `sick`（病假）→ 点表单下方的 **Balance** 按钮。结果里 **BALANCE** 是余额，**RESERVED** 是被待审批申请占用的天数。再点 **Back to <你的姓名>** 回到自己的记录。
**怎样提交申请：** 导航点 **Employee** → 点自己的名字 → 点 **Request** → **Leave type** 键入 `annual`；**First day**、**Last day** 是日期选择框，选日期表里的日期；**Reason** 是下拉框（清单没写原因时不选）→ 点表单下方的 **Request** 按钮 → 页面显示 **Done.** → 点 **Open the result** 打开新申请。
**怎样打开一条申请：** 导航点 **Leave request**，在列表的 **NAME** 一栏点申请的名称。状态是名称右边的小标签。页面上的日期显示成 `Jan 13, 2027` 这种形式。

## 0. 升级之前（D1，在管理员的终端上）

1.1 版没有给员工的页面，这两个申请在管理员的电脑上提交：管理员输入命令，**你自己输入你的密码**。

- [ ] 0.1 提交 P1（年假 2 天，原因 vacation）。屏幕打印 `STORED: request a1-1 … 2 days, pending with <经理姓名>`。
- [ ] 0.2 经理批准 P1 之后，提交 P2（年假 1 天，原因 family）。屏幕打印 `STORED: request a1-2 … pending`。

## 1. SCN-608 升级之后旧申请仍可读（D1，管理员通知“已升级到 2.0”之后）

- [ ] 1.1 在浏览器登录。导航里能看到 **Inbox**、**Department**、**Employee**、**Leave request**、**Leave approval step**、**Leave type**。
- [ ] 1.2 点 **Leave request**，列表里有两条申请：`a1-1`（P1）和 `a1-2`（P2）。
- [ ] 1.3 打开 P1：状态 **Approved**，**Days** 为 2，**Reason**（第二个）为 Vacation，**First day**、**Last day** 是 P1 的日期。
  （这条申请是 1.1 下写入的，升级后原样可读。）
- [ ] 1.4 打开 P2：状态 **Pending**，**Days** 为 1，**Reason**（第二个）为 Family，**Principal of the current approver** 是经理，**Due on** 是升级前记下的到期日：__________
- [ ] 1.5 查年假余额：BALANCE **13**，RESERVED 1（P2 占用）。（升级前后余额相同。）
- [ ] 1.6 等经理批准 P2（经理清单第 1 节）之后再打开 P2：状态 **Approved**；年假余额 **12**。

## 2. SCN-601 短假由经理批准（D1）

- [ ] 2.1 提交 Q1：`annual`，2 个工作日，**Reason** 选 Vacation。页面显示 **Done.**。
- [ ] 2.2 点 **Open the result**：申请名称 `a1-3`，状态 **Pending**，**Days** 为 2，**Principal of the current approver** 是经理的姓名。查余额：BALANCE 12，RESERVED 2。
- [ ] 2.3 **Inbox** 里 **YOUR REQUESTS THAT WAIT FOR A DECISION (1)** 下有一个条目，**REQUEST** 一栏是 `a1-3`，**APPROVER** 是经理；条目上有 **Withdraw** 和 **History** 两个按钮。**这一步只看，不要撤回 Q1**（误点了 **Withdraw** 会先出现确认，点 **Back** 返回即可）。
- [ ] 2.4 经理批准后重新打开 Q1（或刷新页面）：状态 **Approved**。点右上角的 **History**：最上面一条写 “Changed by <你的姓名> · Pending → Approved”，下一行 “Approved by <经理姓名>”，带时间（UTC）。点 **Back to the record** 返回。
- [ ] 2.5 年假余额：**10**。
- [ ] 2.6（SCN-601 A2）提交 Q2：`annual`，1 天（名称 `a1-4`）。经理驳回（经理在 Inbox 的条目上点 **Reject** 并确认）后：状态 **Rejected**，页面上的 **Decline**、**Withdraw** 都变灰；年假余额仍是 BALANCE **10**，RESERVED 0。

## 3. SCN-602 超过余额的申请被拒（D1）

- [ ] 3.1 提交 Q3：`annual`，11 个工作日（余额只有 10）。
  → **提交不成功**：页面停在表单上，**First day** 和 **Last day** 两栏下面各有一行红字 `insufficient_balance: … (available: 10, requested: 11)`。
- [ ] 3.2 点 **Leave request**：列表里**没有**多出一条申请。年假余额仍是 **10**。
- [ ] 3.3（A4）提交 Q4：第一天是周六，最后一天是周日。→ 被拒，两栏下面的红字是 `no_business_days: the period holds no business day`。
- [ ] 3.4（A5，可选）提交一个第一天在今年 12 月、最后一天在明年 1 月的申请（例如 2027-12-30 到 2028-01-04）。→ 被拒，红字以 `invalid_period` 开头。之后点 **Leave request**：列表里仍然没有多出申请。

## 4. SCN-603 超过三天需要两级审批（D1）

- [ ] 4.1 提交 Q5：`annual`，4 个工作日。
- [ ] 4.2 打开结果：名称 `a1-5`，状态 **Pending**，**Days** 为 4，**Principal of the current approver** 是经理，**Open steps** 显示两步（`0, 1`），**Level** 为 0。
- [ ] 4.3 经理批准后重新打开 Q5：状态仍是 **Pending**，**Principal of the current approver** 变成**部门负责人**，**Level** 为 1，**Open steps** 为 `1`。年假余额仍是 BALANCE **10**（还没扣），RESERVED 4。
- [ ] 4.4 部门负责人批准后重新打开 Q5：状态 **Approved**。**History** 里有三条记录，最新的在最上面：“Approved by <部门负责人姓名>”（Pending → Approved）、“Approved by <经理姓名>”、最下面是 “Created by <你的姓名>”，各带时间。
- [ ] 4.5 年假余额：**6**。

## 5. SCN-605 超期自动升级（D1 提交，D4 收尾）

- [ ] 5.1 **D1**：提交 Q7：`annual`，1 天（名称 `a1-6`）。状态 **Pending**，**Principal of the current approver** 是经理。查余额：BALANCE 6，RESERVED 1。
  记下 **Due on**：__________（应为 D3 的日期）
- [ ] 5.2 **D4，08:00 以后**：打开 Q7。状态仍是 **Pending**，但 **Principal of the current approver** 已经变成**部门负责人**，**Level** 为 1，**Due on** 变成 D4 之后的第二个工作日，没有人手工改过。点 **History**：最上面一条的日期是 D4（时间是 UTC，`12:0x AM UTC` 即北京时间 08:0x），“Changed fields” 里 **Principal of the current approver** 一行是 <经理姓名> → <部门负责人姓名>，**Level** 是 0 → 1。
  （这条记录写 “Changed by <你的姓名>”，没有 “Approved by”：升级流程以申请人的名义自动运行，不是你手工操作的。）
- [ ] 5.3 部门负责人批准后重新打开 Q7：状态 **Approved**。年假余额：BALANCE **5**，RESERVED 0。

## 6. SCN-606 撤回已批准的申请，天数退回（D2）

- [ ] 6.1 提交 Q8：`annual`，2 个工作日（名称 `a1-7`）。等经理批准。
- [ ] 6.2 批准后：状态 **Approved**；年假余额 BALANCE **4**（RESERVED 1，是还在等待的 Q7）。
- [ ] 6.3 打开 Q8（**Leave request** → `a1-7`；已批准的申请不在 Inbox 里），点 **Withdraw**；下一页写 “Nothing needs to be filled in.”，再点一次 **Withdraw** 按钮；页面显示 **Done.** 和 “RESULT: Cancelled”。点 **Back to a1-7**：状态 **Cancelled**；**Decline**、**Withdraw** 都是灰的，不再有可用的操作。
- [ ] 6.4 年假余额回到 BALANCE **6**（RESERVED 1）。
- [ ] 6.5 病假余额（**Balance**，`sick`）：BALANCE **10**，RESERVED 0，全程没有变过。

## 偏差记录

| 步骤 | 时间 | 看到了什么 |
|---|---|---|
| | | |
| | | |

我确认以上打勾的步骤是我本人用自己的账号在浏览器里（第 0 节在管理员终端上）完成的，看到的结果与清单一致（偏差已写明）。

签名：____________　　日期：____________
