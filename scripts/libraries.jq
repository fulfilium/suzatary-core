# One crate's rustdoc JSON -> its public items, one line per defining module:
# `module` - the module's first doc line: the names it defines that a caller can reach.
# A name is reached through the public `use`s from the crate root, so a private module's public
# item shows under the module that defines it. Re-exports of another crate stand as `crate::name`.
def first($docs): (($docs // "") | split("\n")[0] // "") | gsub("^\\s+|\\s+$"; "")
  | sub("[:.]$"; "") | if length > 90 then .[:89] + "…" else . end;
def kind: .inner | keys[0];

. as $c
| def at($id): $c.index[($id | tostring)];
  def home($id): ($c.paths[($id | tostring)].path // null);
  def named($it; $name; $id; $depth):
    if $it == null then {module: "(another crate)", name: $name}
    else {module: (home($id) | if . == null then "(unnamed)" else .[:-1] | join("::") end), name: $name} end;
  def emit($id; $name; $depth):
    at($id) as $it
    | if $it == null or $depth > 6 then empty
      elif ($it.visibility != "public") then empty
      elif ($it | kind) == "use" then
        $it.inner.use as $u
        | if $u.id == null then {module: "(another crate)", name: ($u.source)}
          elif $u.is_glob then
            (at($u.id) as $t | if $t != null and ($t | kind) == "module"
              then $t.inner.module.items[] as $m | emit($m; null; $depth + 1) else empty end)
          else emit($u.id; $u.name; $depth + 1) end
      elif ($it | kind) as $k | ["module","struct","enum","union","trait","type_alias","macro","proc_macro","constant","static","function"] | any(. == $k) then
        (if ($it | kind) != "module" then {module: (home($id) | if . == null then "(unnamed)" else .[:-1] | join("::") end), name: ($name // $it.name)} else empty end),
        (if ($it | kind) == "module" then $it.inner.module.items[] as $m | emit($m; null; $depth + 1) else empty end)
      else empty end;
  [at($c.root).inner.module.items[] as $m | emit($m; null; 0)]
| map(.module |= (split("::")[:2] | join("::"))) | unique | group_by(.module)[]
| .[0].module as $m
| ($m | split("::")) as $p
| (if $m == "(another crate)" or $m == "(unnamed)" then ""
   elif ($p | length) == 1 then first(at($c.root).docs)
   else first([$c.index[] | select(.name == $p[-1] and (.inner | has("module")))][0].docs) end) as $d
| "- `\($m)`\(if $d == "" then "" else " - " + $d end): " + (map(.name) | unique | join(", "))
