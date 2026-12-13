// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The lines of a folder tree (docs/qt-quick.md, "The folder tree"): one
// implementation for every page that shows folders, the sidebars of
// Bookmarks and Letters (FolderTree.qml) and the Notes page's list, where
// each folder's notes come under it (NotesPage.qml, `tree`). Paths are
// written "a/b"; a folder named only by what lies in it is a folder too.
//
// `rows(options)` gives the lines in their order:
// - `all`, when named: a first line for everything, its path "";
// - `tops` ({path, label, icon}, Letters' states): lines kept in the order
//   given, each with the folders under its path, drawn with its label;
// - the other folders by name, case aside, each followed by its own folders,
//   then (`withItems`) by what lies in it.
// A folder's line: {type: "folder", path, title, icon, depth, open,
// children, count, top}, `count` the items in it and below; an item's
// line: {type: "item", item, depth}. `open` (path → true) unfolds a folder,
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
        const withItems = options.withItems === true
        const made = () => ({ folders: {}, items: [], count: 0 })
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
        for (const item of options.items || []) {
            const node = at(folderOf(item) || "", item)
            if (withItems)
                node.items.push(item)
        }
        const out = []
        if ((options.all || "") !== "")
            out.push({ type: "folder", path: "", title: options.all, icon: options.allIcon || "", depth: 0, open: true, children: false, count: root.count, top: true })
        const walk = (node, prefix, depth, names) => {
            for (const name of names) {
                const path = prefix === "" ? name : prefix + "/" + name
                const child = node.folders[name]
                const top = depth === 0 ? tops.find(t => t.path === name) : undefined
                const inside = Object.keys(child.folders)
                const unfolded = open === null || open[path] === true
                out.push({
                    type: "folder",
                    path: path,
                    title: top ? top.label : name,
                    icon: top ? top.icon || "" : "",
                    depth: depth,
                    open: unfolded,
                    children: inside.length > 0 || (withItems && child.items.length > 0),
                    count: child.count,
                    top: top !== undefined
                })
                if (unfolded)
                    walk(child, path, depth + 1, inside.sort(nodes.byName))
            }
            if (withItems)
                for (const item of node.items)
                    out.push({ type: "item", item: item, depth: depth })
        }
        const topNames = tops.map(t => t.path)
        walk(root, "", 0, topNames.concat(Object.keys(root.folders).filter(n => topNames.indexOf(n) < 0).sort(nodes.byName)))
        return out
    }
}
