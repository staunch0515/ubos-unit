// The list of a class: the rows the principal may read, in a table whose columns are the
// fields of the payload (DSN-WSP-106). Sorting and the filter work on the loaded rows;
// "Load more" asks the Server for the next page.

import { useMemo, useState, type ReactNode } from "react";
import {
  createColumnHelper, flexRender, getCoreRowModel, getFilteredRowModel, getSortedRowModel, useReactTable,
  type SortingState,
} from "@tanstack/react-table";
import { Button, Input, Label, SearchField } from "react-aria-components";
import { useApi } from "../context";
import { go, useLoad } from "../hooks";
import { plain, short } from "../format";
import type { ListPayload, Row } from "../types";
import { Show } from "../widgets/catalogue";
import { StatusBadge } from "../widgets/status";
import { Failure, Loading, PageHead } from "./parts";

const column = createColumnHelper<Row>();
const MAX_COLUMNS = 7;

export function ListScreen({ cls }: { cls: string }): ReactNode {
  const api = useApi();
  const first = useLoad<ListPayload>(() => api.list(cls), cls);
  const [more, setMore] = useState<{ rows: Row[]; cursor?: string; names: ListPayload } | null>(null);
  const [sorting, setSorting] = useState<SortingState>([]);
  const [filter, setFilter] = useState("");
  const [failed, setFailed] = useState<Error>();

  const payload = first.data;
  const names = more?.names ?? payload;
  const rows = useMemo(() => [...(payload?.rows ?? []), ...(more?.rows ?? [])], [payload, more]);
  const cursor = more ? more.cursor : payload?.cursor;
  const stateful = rows.some((r) => r.state);

  const columns = useMemo(() => {
    // the first column names the row and opens it; then the fields that hold a value in
    // a loaded row, the required ones first
    const cols = [
      column.accessor((r) => r.title ?? r.slug ?? "", {
        id: "$title",
        header: "Name",
        cell: (c) => <a href={`#/o/${c.row.original.object_id}`}>{short(c.getValue()) || "Open"}</a>,
      }),
    ];
    const fields = (payload?.fields ?? [])
      .filter((f) => rows.some((r) => {
        const v = r.data[f.name];
        return v !== undefined && v !== null && v !== "" && v !== r.title;
      }))
      .sort((a, b) => Number(b.required) - Number(a.required))
      .slice(0, MAX_COLUMNS);
    for (const f of fields) {
      cols.push(column.accessor((r) => plain(r.data[f.name]), {
        id: f.name,
        header: f.label,
        cell: (c) => <Show field={f} value={c.row.original.data[f.name]} names={names ?? {}} />,
        meta: { figure: f.widget === "number" || f.widget === "decimal" },
      }));
    }
    if (stateful) {
      cols.push(column.accessor((r) => r.state ?? "", {
        id: "$state",
        header: "Status",
        cell: (c) => <StatusBadge state={c.row.original.state} />,
      }));
    }
    return cols;
  }, [payload, rows, names, stateful]);

  const table = useReactTable({
    data: rows,
    columns,
    state: { sorting, globalFilter: filter },
    onSortingChange: setSorting,
    onGlobalFilterChange: setFilter,
    getRowId: (r) => r.object_id,
    getCoreRowModel: getCoreRowModel(),
    getSortedRowModel: getSortedRowModel(),
    getFilteredRowModel: getFilteredRowModel(),
  });

  if (first.error) return <Failure error={first.error} />;
  if (!payload) return <Loading />;

  const loadMore = () => {
    if (!cursor) return;
    api.list(cls, cursor).then(
      (next) => setMore((m) => ({
        rows: [...(m?.rows ?? []), ...next.rows],
        cursor: next.cursor,
        names: {
          ...next,
          related: { ...names?.related, ...next.related },
          principals: { ...names?.principals, ...next.principals },
        },
      })),
      (e: Error) => setFailed(e),
    );
  };
  const shown = table.getRowModel().rows;

  return (
    <section aria-labelledby="list-title">
      <PageHead title={<span id="list-title">{payload.label}</span>} lead={payload.description}>
        <SearchField className="search" value={filter} onChange={setFilter} aria-label={`Filter ${payload.label}`}>
          <Label className="sr-only">Filter</Label>
          <Input placeholder="Filter" />
        </SearchField>
        {payload.permissions.create && (
          <Button className="button primary" onPress={() => go(`/c/${encodeURIComponent(cls)}/new`)}>New</Button>
        )}
      </PageHead>
      {failed && <Failure error={failed} />}
      <div className="frame">
        <table className="grid">
          <thead>
            {table.getHeaderGroups().map((g) => (
              <tr key={g.id}>
                {g.headers.map((h) => {
                  const sorted = h.column.getIsSorted();
                  return (
                    <th key={h.id} scope="col" aria-sort={sorted === "asc" ? "ascending" : sorted === "desc" ? "descending" : "none"}>
                      <button type="button" onClick={h.column.getToggleSortingHandler()}>
                        {flexRender(h.column.columnDef.header, h.getContext())}
                        <span aria-hidden="true">{sorted === "asc" ? " ▲" : sorted === "desc" ? " ▼" : ""}</span>
                      </button>
                    </th>
                  );
                })}
              </tr>
            ))}
          </thead>
          <tbody>
            {shown.map((r) => (
              <tr key={r.id}>
                {r.getVisibleCells().map((c, i) => {
                  const body = flexRender(c.column.columnDef.cell, c.getContext());
                  const figure = (c.column.columnDef.meta as { figure?: boolean } | undefined)?.figure;
                  return i === 0
                    ? <th key={c.id} scope="row">{body}</th>
                    : <td key={c.id} className={figure ? "figure" : undefined}>{body}</td>;
                })}
              </tr>
            ))}
          </tbody>
        </table>
        {shown.length === 0 && (
          <p className="empty pad">{rows.length === 0 ? "Nothing to show." : "No row matches the filter."}</p>
        )}
      </div>
      <p className="hint foot" role="status">
        {shown.length === rows.length ? `${rows.length} shown` : `${shown.length} of ${rows.length} shown`}
        {cursor && <Button className="button quiet" onPress={loadMore}>Load more</Button>}
      </p>
    </section>
  );
}
