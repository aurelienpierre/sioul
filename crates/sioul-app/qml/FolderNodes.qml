// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The lines of a folder tree (docs/qt-quick.md, "The folder tree"): one
// implementation for every page that shows folders (FolderTree.qml). Paths are
// written "a/b"; a folder named only by what lies in it is a folder too.
//
// `rows(options)` gives the lines in their order:
// - `all`, when named: a first line for everything, its path "";
// - `virtuals` ({path, label, icon, takes}): more lines that are views, not
//   folders, after it (Notes' "Changed lately"); their paths start with "/";
// - `tops` ({path, label, icon}, Letters' states): lines kept in the order
//   given, each with the folders under its path, drawn with its label;
// - the other folders by name, case aside, each followed by its own folders,
//   then (`withItems`) by what lies in it.
// A folder's line: {type: "folder", path, title, icon, depth, open,
// children, count, top}, `count` the items in it and below; an item's
// line: {type: "item", item, depth}. `look(path)`, when given, says more of a
// line ({title, icon, quiet, cloud, dot, dotFolded, colour, fold},
// FolderTree.qml), kept in its `look`. `ordered` keeps the folders in the
// order given rather than by name (Mail's: the server's purposes first).
// `open` (path → true) unfolds a folder,
// the others folded; left out, every folder shows unfolded.

import QtQuick

QtObject {
    id: nodes

    // By name, case aside, as the Notes page always sorted its folders.
    function byName(a, b) {
        return a.toLowerCase().localeCompare(b.toLowerCase())
    }

    function rows(options) {
        const tops = options.tops || []
        const folderOf = options.folderOf || (item => item.folder || "")
        const open = options.open === undefined ? null : options.open
        const look = options.look || (path => null)
        // The order given, by path: never an object's own order, which puts a folder named "2026" first.
        const rank = {}
        if (options.ordered === true)
            (options.folders || []).forEach((path, i) => rank[path] = i)
        const sorted = (names, prefix) => options.ordered === true ? names.sort((a, b) => (rank[prefix + a] ?? Infinity) - (rank[prefix + b] ?? Infinity) || nodes.byName(a, b)) : names.sort(nodes.byName)
        const made = () => ({ folders: {}, count: 0 })
        const root = made()
        // The node of a path, made on the way; each one passed counts `item` when given.
        const at = (path, item) => {
            let node = root
            if (item !== undefined)
                root.count += 1
            for (const part of path === "" ? [] : path.split("/")) {
                node.folders[part] = node.folders[part] || made()
                node = node.folders[part]
                if (item !== undefined)
                    node.count += 1
            }
            return node
        }
        for (const top of tops)
            at(top.path)
        for (const folder of options.folders || [])
            at(folder)
        for (const item of options.items || [])
            at(folderOf(item) || "", item)
        const out = []
        if ((options.all || "") !== "")
            out.push({ type: "folder", path: "", title: options.all, icon: options.allIcon || "", depth: 0, open: true, children: false, count: root.count, top: true, virtual: true, look: {} })
        for (const line of options.virtuals || [])
            out.push({ type: "folder", path: line.path, title: line.label, icon: line.icon || "", depth: 0, open: true, children: false, count: 0, top: false, virtual: true, look: {} })
        const walk = (node, prefix, depth, names) => {
            for (const name of names) {
                const path = prefix === "" ? name : prefix + "/" + name
                const child = node.folders[name]
                const top = depth === 0 ? tops.find(t => t.path === name) : undefined
                const inside = Object.keys(child.folders)
                const unfolded = open === null || open[path] === true
                const seen = look(path) || {}
                out.push({
                    type: "folder",
                    path: path,
                    title: top ? top.label : seen.title || name,
                    icon: top ? top.icon || "" : seen.icon || "",
                    depth: depth,
                    open: unfolded,
                    children: inside.length > 0,
                    count: child.count,
                    top: top !== undefined,
                    virtual: false,
                    look: seen
                })
                if (unfolded)
                    walk(child, path, depth + 1, sorted(inside, path + "/"))
            }
        }
        const topNames = tops.map(t => t.path)
        walk(root, "", 0, topNames.concat(sorted(Object.keys(root.folders).filter(n => topNames.indexOf(n) < 0), "")))
        return out
    }
}
