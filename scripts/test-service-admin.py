"""Hosted-only root broker fixtures; never touch deployment services."""
import json
import os
from pathlib import Path
import pwd
import select
import signal
import subprocess
import time
import unittest

def run_suite(web):
    if os.environ.get("GITHUB_ACTIONS") != "true" or os.getuid() == 0:
        raise RuntimeError("Hosted disposable service fixtures only")
    root = web.ROOT
    admin = web.admin
    owner = pwd.getpwnam(web.USER)
    service_user = "atomos-service-fixture"
    peer_user = "atomos-peer-fixture"
    peer_created = False
    config_dir = Path("/etc/atomos-admin-fixture")
    binary_dir = Path("/usr/local/libexec/atomos-admin-fixture")
    runtime = Path("/run/atomos-admin")
    unit = Path("/etc/systemd/system/atomos-managed-fixture.service")
    broker_unit=Path("/etc/systemd/system/atomos-admin-fixture.service")
    for path in (config_dir, binary_dir, runtime, unit, broker_unit):
        if path.exists():
            raise RuntimeError("Refusing to replace existing service fixture paths")
    created = False
    process = None
    fixture = None
    try:
        admin("useradd","--no-create-home","--user-group","--shell","/usr/sbin/nologin",service_user)
        created = True
        uid = pwd.getpwnam(service_user).pw_uid
        # Permit the negative peer to reach the socket's DAC boundary, so the
        # assertion exercises SO_PEERCRED rather than an inaccessible ELF.
        admin("useradd","--no-create-home","--gid",str(owner.pw_gid),"--shell","/usr/sbin/nologin",peer_user)
        peer_created = True
        for path in (config_dir,binary_dir):
            admin("install","-d","-o","root","-g","root","-m","0755",str(path))
        broker = binary_dir/"atomos-admin"
        tool_client = binary_dir/"atomos-tools"
        admin("install","-o","root","-g","root","-m","0755",str(root/"target/debug/atomos-tools"),str(tool_client))
        probe = binary_dir/"probe"
        admin("install","-o","root","-g","root","-m","0755",str(root/"target/release/atomos-admin"),str(broker))
        admin("install","-o","root","-g","root","-m","0755",str(root/"target/release/examples/managed_service_probe"),str(probe))
        config = config_dir/"config.json"
        policy_config = dict(socket=str(runtime/"control.sock"),uid=owner.pw_uid,gid=owner.pw_gid,
            services=[dict(name="fixture",uid=uid,executable=str(probe),args=[])])
        admin("tee",str(config),data=json.dumps(policy_config))
        admin("chmod","0644",str(config))
        rendered = admin(str(broker),"--render=fixture","--config",str(config)).stdout
        admin("tee",str(unit),data=rendered)
        admin("chmod","0644",str(unit))
        admin("systemctl","daemon-reload")
        policy = admin(str(broker),"--policy","--config",str(config)).stdout.strip()
        assert len(policy)==64
        broker_text=(root/"deploy/atomos-admin.service.in").read_text().replace("StandardError=null","StandardError=journal").replace("@OWNER_GROUP@",str(owner.pw_gid)).replace("@BROKER@",str(broker)).replace("@CONFIG@",str(config))
        admin("tee",str(broker_unit),data=broker_text)
        admin("chmod","0644",str(broker_unit))
        admin("systemctl","daemon-reload")
        admin("systemctl","start",broker_unit.name)
        due=time.monotonic()+4
        while subprocess.run(web.ADMIN+["-u",web.USER,"--","test","-w",str(runtime/"control.sock")],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL).returncode != 0:
            if time.monotonic()>due:
                # Only hosted disposable units. Print bounded status and our
                # fixed diagnostic categories; never raw environment/config.
                status=admin("systemctl","show",broker_unit.name,"--property=ActiveState,SubState,Result,ExecMainCode,ExecMainStatus").stdout
                print("BROKER_FIXTURE_STATUS "+status.replace("\n"," "),flush=True)
                lines=admin("journalctl","-u",broker_unit.name,"-n","30","--no-pager","--output=cat").stdout.splitlines()
                for line in lines:
                    if line.startswith(("Broker startup:","Service broker refused")):print(line[:200],flush=True)
                raise AssertionError("broker fixture startup timeout")
            time.sleep(.02)
        # A real unsupported mount is confined to a fresh private mount
        # namespace. It must be rejected before the broker can listen.
        overlay_probe = """import subprocess,sys
from pathlib import Path
base=Path(sys.argv[3])/"overlay"
base.mkdir()
for name in ["lower","upper","work","merged"]:(base/name).mkdir()
options="lowerdir="+str(base/"lower")+",upperdir="+str(base/"upper")+",workdir="+str(base/"work")
subprocess.run(["mount","-t","overlay","overlay","-o",options,str(base/"merged")],check=True,capture_output=True)
result=subprocess.run([sys.argv[1],"--serve","--config",sys.argv[2]],text=True,capture_output=True,timeout=4)
assert result.returncode!=0 and "unsupported filesystem view" in result.stderr
"""
        admin("unshare","--mount","--propagation","private","--","python3","-c",overlay_probe,str(broker),str(config),str(binary_dir))
        # Exercise the production isolated channel before higher-level tasks.
        inspected=subprocess.run(web.ADMIN+["-u",web.USER,"--",str(tool_client),"--service-socket",str(runtime/"control.sock"),"--service-policy",policy],
            input=json.dumps(dict(op="service",service="fixture",action="inspect")),text=True,capture_output=True,timeout=7)
        if inspected.returncode != 0:
            print("SERVICE_FIXTURE_CHANNEL "+inspected.stdout[:500],flush=True)
            status=admin("systemctl","show",broker_unit.name,"--property=ActiveState,SubState,Result,ExecMainCode,ExecMainStatus").stdout
            print("BROKER_FIXTURE_STATUS "+status.replace("\n"," "),flush=True)
            for line in inspected.stderr.splitlines():
                if line.startswith("Service client:"):print(line[:200],flush=True)
            lines=admin("journalctl","-u",broker_unit.name,"-n","30","--no-pager","--output=cat").stdout.splitlines()
            for line in lines:
                if line.startswith(("Broker request:","Broker startup:","Service broker refused")):print(line[:200],flush=True)
            raise AssertionError("isolated service inspection failed")
        client=dict(socket=str(runtime/"control.sock"),policy=policy)
        fixture=web.Fixture(local=True,services=client)
        _,cookie,csrf=fixture.login()
        assert cookie
        def session():
            code,_,body=fixture.request("GET","/api/session",cookie=cookie)
            assert code==200
            result=json.loads(body)
            assert result["services"] is True
            return result["scope"]
        scope=session()
        def submit(op,key):
            payload=dict(key=key,goal="service fixture",scope=scope,
                request=dict(op="service",service="fixture",action=op))
            code,_,body=fixture.request("POST","/api/tasks",payload,cookie,csrf)
            assert code==200, "service task admission failed"
            id_=json.loads(body)["id"]
            due=time.monotonic()+6
            while time.monotonic()<due:
                code,_,body=fixture.request("GET",f"/api/task/{id_}",cookie=cookie)
                task=json.loads(body)
                if task["state"]=="completed":break
                if task["state"] not in ["queued","running"]:
                    print("SERVICE_FIXTURE_TASK "+json.dumps({k:task.get(k) for k in ["state","dispatches","failure"]}),flush=True)
                    lines=admin("journalctl","-u",broker_unit.name,"-n","30","--no-pager","--output=cat").stdout.splitlines()
                    for line in lines:
                        if line.startswith(("Broker request:","Broker startup:","Service broker refused")):print(line[:200],flush=True)
                    raise AssertionError("service task interrupted")
                time.sleep(.02)
            else:raise AssertionError("service task deadline")
            code,_,body=fixture.request("GET",f"/api/task/{id_}/result",cookie=cookie)
            assert code==200
            return id_,json.loads(body),payload
        def independent():
            text=admin("systemctl","show",unit.name,"--property=ActiveState,InvocationID,MainPID").stdout
            return dict(l.split("=",1) for l in text.splitlines())
        id_,out,payload=submit("start","service-start")
        assert out["output"]["state"]["active"] is True
        time.sleep(.25)
        before=independent()
        assert before["ActiveState"]=="active" and int(before["MainPID"])>0
        assert not (config_dir/"escape").exists()
        code,_,body=fixture.request("POST","/api/tasks",payload,cookie,csrf)
        assert code==200 and json.loads(body)["id"]==id_ and json.loads(body)["dispatches"]==1
        assert independent()["InvocationID"]==before["InvocationID"]
        _,out,_=submit("restart","service-restart")
        after=independent()
        assert after["ActiveState"]=="active" and after["InvocationID"]!=before["InvocationID"]
        _,out,_=submit("stop","service-stop")
        assert independent()["ActiveState"]=="inactive" and out["output"]["state"]["active"] is False
        submit("inspect","service-inspect")
        if os.environ.get("SERVICE_BENCH")=="1":
            samples=[]
            for i in range(20):
                started=time.monotonic()
                submit("inspect","service-sample-"+str(i))
                samples.append((time.monotonic()-started)*1000)
            samples.sort()
            print("service_task mode=verified_inspection samples=20 errors=0 p50_ms=%.6f p95_ms=%.6f p99_ms=%.6f" %
                  (samples[9],samples[18],samples[19]))
        fixture.stop();fixture.start()
        _,cookie,csrf=fixture.login()
        code,_,body=fixture.request("POST","/api/tasks",payload,cookie,csrf)
        assert code==200 and json.loads(body)["id"]==id_ and json.loads(body)["dispatches"]==1
        assert independent()["ActiveState"]=="inactive", "restart must not replay saved starts"
        assert fixture.request("POST","/api/tasks",dict(payload,key="unsafe-op",request=dict(op="service",service="fixture",action="enable")),cookie,csrf)[0]==400
        assert fixture.request("POST","/api/tasks",dict(payload,key="no-auth"))[0]==401
        assert fixture.request("POST","/api/tasks",dict(payload,key="no-csrf"),cookie)[0]==403
        def direct(service="fixture",action="start",policy_=policy,user=web.USER):
            args=[str(tool_client),"--service-socket",str(runtime/"control.sock"),"--service-policy",policy_]
            return subprocess.run(web.ADMIN+["-u",user,"--",*args],
                input=json.dumps(dict(op="service",service=service,action=action)),text=True,capture_output=True,timeout=7)
        assert direct(service="ssh").returncode!=0
        assert direct(policy_="0"*64).returncode!=0
        assert direct(user=peer_user).returncode!=0
        assert independent()["ActiveState"]=="inactive"
        if os.environ.get("WEB_BROWSER_TEST")=="1":
            from playwright.sync_api import sync_playwright,expect
            with sync_playwright() as playwright:
                browser=playwright.chromium.launch()
                page=browser.new_page(ignore_https_errors=True)
                external=[]
                page.on("request",lambda r: external.append(r.url) if not r.url.startswith(fixture.origin+"/") else None)
                page.goto(fixture.origin)
                page.get_by_label("Username",exact=True).fill(web.USER)
                page.get_by_label("Password",exact=True).fill(web.PASSWORD)
                page.get_by_role("button",name="Sign in",exact=True).click()
                page.wait_for_selector("#workspace:not([hidden])")
                page.locator("#operation").select_option("service_start")
                page.locator("#file-path").fill("fixture")
                page.locator("#goal").fill("Start the registered fixture")
                page.get_by_role("button",name="Run local action",exact=True).click()
                expect(page.locator("#message")).to_contain_text("accepted and saved")
                import re
                accepted=re.search(r"Task #([1-9][0-9]*) accepted",page.locator("#message").inner_text())
                assert accepted is not None
                browser_id=int(accepted.group(1))
                page.reload()
                row=page.locator(".task").filter(has=page.get_by_text(f"Task #{browser_id}",exact=True))
                expect(row).to_contain_text("completed",timeout=10000)
                row.get_by_role("button",name="Inspect",exact=True).click()
                expect(page.locator("#result")).to_contain_text("Service fixture: running")
                assert independent()["ActiveState"]=="active"
                assert not external
                page.screenshot(path="web-service-desktop.png",full_page=True)
                page.set_viewport_size({"width":390,"height":844})
                page.screenshot(path="web-service-mobile.png",full_page=True)
                for element in page.locator("body *:visible").all():
                    box=element.bounding_box()
                    if box:assert box["x"]>=-1 and box["x"]+box["width"]<=391
                browser.close()
            submit("stop","browser-service-stop")
            print("PASS: real Chromium registered-service submit, reload, verified result and mobile layout")
        # Kill the web actor after a real system-manager effect is observable.
        # Whether its receipt made it to durable storage is intentionally unknown.
        crash_payload=dict(key="service-crash",goal="crash fixture",scope=scope,
            request=dict(op="service",service="fixture",action="start"))
        code,_,body=fixture.request("POST","/api/tasks",crash_payload,cookie,csrf)
        assert code==200
        crash_id=json.loads(body)["id"]
        due=time.monotonic()+5
        while time.monotonic()<due:
            crash_state=independent()
            if crash_state["ActiveState"]=="active":break
        else:raise AssertionError("service crash fixture never dispatched")
        fixture.stop(signal.SIGKILL)
        fixture.start()
        _,cookie,csrf=fixture.login()
        code,_,body=fixture.request("GET",f"/api/task/{crash_id}",cookie=cookie)
        saved=json.loads(body)
        assert code==200 and saved["state"] in ["interrupted","completed"] and saved["dispatches"]==1
        time.sleep(.1)
        assert independent()["InvocationID"]==crash_state["InvocationID"],"crash recovery repeated administration"
        submit("stop","crash-service-stop")
        # A modified protected unit must fail before service dispatch.
        admin("tee",str(unit),data=rendered+"ExecStartPost=/usr/bin/false\n")
        admin("systemctl","daemon-reload")
        assert direct().returncode!=0
        assert independent()["ActiveState"]=="inactive"
        admin("tee",str(unit),data=rendered)
        admin("systemctl","daemon-reload")
        # A changed executable invalidates the admitted policy digest.
        admin("touch",str(probe))  # metadata-only changes preserve the content policy
        assert direct(action="inspect").returncode==0
        admin("tee","-a",str(probe),data="changed")
        assert direct().returncode!=0
        assert independent()["ActiveState"]=="inactive"
        print("PASS: real broker/service tasks, independent start-stop-restart identity, duplicate/restart safety, OS peer authorization, stale policy, protected-unit drift, egress and filesystem denial")
    finally:
        if fixture is not None: fixture.close()
        if broker_unit.exists():
            admin("systemctl","stop",broker_unit.name)
            admin("rm","--",str(broker_unit))
        if process is not None:
            if process.poll() is None:
                os.killpg(process.pid,signal.SIGTERM)
                process.wait(timeout=5)
            if process.stderr:process.stderr.close()
        if unit.exists():
            admin("systemctl","stop",unit.name)
            admin("rm","--",str(unit))
            admin("systemctl","daemon-reload")
        for path in (config_dir,binary_dir,runtime):
            # Fixed fresh fixture roots checked absent above; never deployment paths.
            if path.exists():admin("rm","-rf","--",str(path))
        if peer_created:admin("userdel",peer_user)
        if created:admin("userdel",service_user)
