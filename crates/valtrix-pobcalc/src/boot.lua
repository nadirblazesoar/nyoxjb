-- Valtrix: runs Path of Building's HeadlessWrapper inside a sandbox.
--
-- Every file the Lua code reads comes from the bundled pack (`vfs_read`, given by the
-- host); nothing is read from or written to disk, no process is started, nothing goes
-- to the network (Path of Building's own update / import code is never reached and its
-- HTTP library is not there). Output from `print` goes to the host log.

local vfs_read, log = ...

-- Files ----------------------------------------------------------------------------

local function memfile(data)
	local pos = 1
	local f = {}
	local function line(keep_eol)
		if pos > #data then return nil end
		local e = data:find("\n", pos, true)
		local s
		if e then
			s = data:sub(pos, keep_eol and e or e - 1)
			pos = e + 1
		else
			s = data:sub(pos)
			pos = #data + 1
		end
		if not keep_eol then s = s:gsub("\r$", "") end
		return s
	end
	function f:read(fmt)
		fmt = fmt or "l"
		if type(fmt) == "number" then
			if pos > #data then return nil end
			local s = data:sub(pos, pos + fmt - 1)
			pos = pos + fmt
			return s
		end
		local c = fmt:gsub("^%*", ""):sub(1, 1)
		if c == "a" then
			local s = data:sub(pos)
			pos = #data + 1
			return s
		elseif c == "L" then
			return line(true)
		elseif c == "n" then
			local s, e = data:find("^%s*[-+]?%d*%.?%d+[eE]?[-+]?%d*", pos)
			if not s then return nil end
			pos = e + 1
			return tonumber(data:sub(s, e))
		end
		return line(false)
	end
	function f:lines() return function() return line(false) end end
	function f:seek(whence, off)
		whence, off = whence or "cur", off or 0
		if whence == "set" then pos = off + 1 elseif whence == "end" then pos = #data + off + 1 else pos = pos + off end
		return pos - 1
	end
	function f:close() return true end
	function f:write() return f end
	function f:flush() return f end
	function f:setvbuf() return true end
	return f
end

-- Writes are accepted and dropped.
local function sink()
	local f = {}
	function f:write() return f end
	function f:read() return nil end
	function f:lines() return function() return nil end end
	function f:seek() return 0 end
	function f:close() return true end
	function f:flush() return f end
	function f:setvbuf() return true end
	return f
end

io.open = function(path, mode)
	mode = mode or "r"
	if mode:find("[wa+]") then return sink() end
	local data = vfs_read(path)
	if not data then return nil, tostring(path) .. ": No such file or directory", 2 end
	return memfile(data)
end
io.lines = function(path)
	if path == nil then return function() return nil end end
	local f = assert(io.open(path, "r"))
	return f:lines()
end
io.read = function() return nil end
io.write = function() return io end
io.popen = nil
io.input, io.output, io.tmpfile = nil, nil, nil

loadfile = function(path)
	local data = vfs_read(path)
	if not data then return nil, "cannot open " .. tostring(path) end
	return loadstring(data, "@" .. path)
end
dofile = function(path)
	return assert(loadfile(path))()
end

-- Modules: preloads, then the pack (Lua files only; no C modules) -----------------------

package.path = "./?.lua;../runtime/lua/?.lua;../runtime/lua/?/init.lua"
package.cpath = ""
package.loadlib = nil
package.loaders = {
	function(name)
		return package.preload[name] or ("\n\tno preload '" .. name .. "'")
	end,
	function(name)
		local rel = name:gsub("%.", "/")
		for template in package.path:gmatch("[^;]+") do
			local path = template:gsub("%?", rel)
			local data = vfs_read(path)
			if data then return assert(loadstring(data, "@" .. path)) end
		end
		return "\n\tno file for '" .. name .. "'"
	end,
}

-- Path of Building only uses these to search and reverse plain text.
package.preload["lua-utf8"] = function()
	return {
		find = string.find,
		gsub = string.gsub,
		match = string.match,
		sub = string.sub,
		reverse = string.reverse,
		len = string.len,
		next = function(s, i)
			i = (i or 0) + 1
			if i > #s then return nil end
			return i
		end,
	}
end

-- System ---------------------------------------------------------------------------

os.execute, os.remove, os.rename, os.tmpname, os.exit = nil, nil, nil, nil, nil
os.getenv = function() return nil end
arg = {}

print = function(...)
	local parts = {}
	for i = 1, select("#", ...) do parts[#parts + 1] = tostring((select(i, ...))) end
	log(table.concat(parts, "\t"))
end

dofile("HeadlessWrapper.lua")
if not build then error(launch and launch.promptMsg or "Path of Building did not start") end
