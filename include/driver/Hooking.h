// SPDX-License-Identifier: AGPL-3.0-only

#pragma once

#include "Logging.h"
#ifdef _WIN32
#include <MinHook.h>
#else
#include <cstdio>
#include <sys/mman.h>
#include <unistd.h>
#endif
#include <cstdint>
#include <map>
#include <mutex>
#include <string>

class IHook
{
public:
	const std::string name;

	IHook(const std::string &name) : name(name) { }
	virtual ~IHook() { }

	virtual void Destroy() = 0;

	static bool Exists(const std::string &name);
	static void Register(IHook *hook);
	static void Unregister(IHook *hook);
	static void DestroyAll();

private:
	static std::mutex hooksMutex;
	static std::map<std::string, IHook *> hooks;
};

template<class FuncType> class Hook : public IHook
{
public:
	FuncType originalFunc = nullptr;
	Hook(const std::string &name) : IHook(name) { }

#ifndef _WIN32
	// Linux: no MinHook, so swap the function pointer in the vtable slot itself.
	// Every object of that class shares the vtable, which is what we want here.
	bool CreateHookInObjectVTable(void *object, int vtableOffset, void *detourFunction)
	{
		if (!object || vtableOffset < 0 || !detourFunction)
			return false;

		void **vtable = *((void ***)object);
		if (!vtable)
			return false;

		slot = &vtable[vtableOffset];
		void *current = __atomic_load_n(slot, __ATOMIC_ACQUIRE);
		if (current == detourFunction)
			return false;

		originalFunc = (FuncType)current;
		if (!WriteSlot(detourFunction))
		{
			LOG("Failed to make vtable writable for %s", name.c_str());
			originalFunc = nullptr;
			slot = nullptr;
			return false;
		}

		LOG("Enabled hook for %s", name.c_str());
		enabled = true;
		detour = detourFunction;
		return true;
	}

	void Destroy()
	{
		// Only put the original back if nobody hooked on top of us since.
		if (enabled && slot && __atomic_load_n(slot, __ATOMIC_ACQUIRE) == detour)
			WriteSlot((void *)originalFunc);
		enabled = false;
	}

private:
	static int QueryAddressProt(const void *addr)
	{
		FILE *f = fopen("/proc/self/maps", "re");
		if (!f)
			return -1;
		int prot = -1;
		char line[512];
		uintptr_t target = (uintptr_t)addr;
		while (fgets(line, sizeof line, f))
		{
			unsigned long lo = 0, hi = 0;
			char perms[8] = {};
			if (sscanf(line, "%lx-%lx %7s", &lo, &hi, perms) == 3 && target >= (uintptr_t)lo && target < (uintptr_t)hi)
			{
				prot = 0;
				if (perms[0] == 'r') prot |= PROT_READ;
				if (perms[1] == 'w') prot |= PROT_WRITE;
				if (perms[2] == 'x') prot |= PROT_EXEC;
				break;
			}
		}
		fclose(f);
		return prot;
	}

	bool WriteSlot(void *value)
	{
		long page = sysconf(_SC_PAGESIZE);
		if (page <= 0)
			page = 4096;

		uintptr_t startAddr = (uintptr_t)slot & ~(uintptr_t)(page - 1);
		uintptr_t endAddr = ((uintptr_t)slot + sizeof(void *) - 1) & ~(uintptr_t)(page - 1);
		size_t span = (size_t)(endAddr - startAddr) + (size_t)page;

		int origProt = QueryAddressProt(slot);
		if (origProt < 0)
			origProt = PROT_READ;

		const bool needProtect = (origProt & PROT_WRITE) == 0;
		if (needProtect && mprotect((void *)startAddr, span, origProt | PROT_READ | PROT_WRITE) != 0)
			return false;

		__atomic_store_n(slot, value, __ATOMIC_RELEASE);

		if (needProtect)
			mprotect((void *)startAddr, span, origProt);
		return true;
	}

	void **slot = nullptr;
	void *detour = nullptr;
	bool enabled = false;
#else
	bool CreateHookInObjectVTable(void *object, int vtableOffset, void *detourFunction)
	{
		if (!object || vtableOffset < 0 || !detourFunction)
			return false;

		// For virtual objects, VC++ adds a pointer to the vtable as the first member.
		// To access the vtable, we simply dereference the object.
		void **vtable = *((void ***)object);
		if (!vtable)
			return false;

		// The vtable itself is an array of pointers to member functions,
		// in the order they were declared in.
		targetFunc = vtable[vtableOffset];

		auto err = MH_CreateHook(targetFunc, detourFunction, (LPVOID *)&originalFunc);
		if (err != MH_OK)
		{
			LOG("Failed to create hook for %s, error: %s", name.c_str(), MH_StatusToString(err));
			return false;
		}

		err = MH_EnableHook(targetFunc);
		if (err != MH_OK)
		{
			LOG("Failed to enable hook for %s, error: %s", name.c_str(), MH_StatusToString(err));
			MH_RemoveHook(targetFunc);
			return false;
		}

		LOG("Enabled hook for %s", name.c_str());
		enabled = true;
		return true;
	}

	void Destroy()
	{
		if (enabled)
		{
			MH_RemoveHook(targetFunc);
			enabled = false;
		}
	}

private:
	bool enabled = false;
	void* targetFunc = nullptr;
#endif
};