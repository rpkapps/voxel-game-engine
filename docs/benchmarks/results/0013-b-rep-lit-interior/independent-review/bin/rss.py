import sys, subprocess, resource, time, json, os
t0 = time.time()
with open(sys.argv[1], "wb") as out:
    r = subprocess.run(sys.argv[2:], stdout=out)
ru = resource.getrusage(resource.RUSAGE_CHILDREN)
print(json.dumps({"argv": sys.argv[2:], "exit": r.returncode, "wall_s": round(time.time() - t0, 1),
                  "ru_maxrss_kib": ru.ru_maxrss, "cpu_s": round(ru.ru_utime + ru.ru_stime, 1),
                  "loadavg_end": os.getloadavg()}), file=sys.stderr)
sys.exit(r.returncode)
