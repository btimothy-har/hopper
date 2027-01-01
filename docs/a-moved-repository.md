# When a repository was moved or renamed

Hopper knows a worksite by its folder. If you move or rename the repository, tell Hopper where it is now. Its channels,
tickets, notes, routines and settings stay, and its agents go on in the same conversations.

Until you do, nothing new starts in that worksite, and git does not work in the working copies of its agents.

## Change the folder

1. Move or rename the repository yourself. Hopper moves no folder.
2. Open **Settings**, **Worksites**, and press **Edit** under the worksite.
3. Enter the new folder by its full path, and press **Next**. Nothing has changed yet.
4. Read what it means. Hopper names the agents that it restarts once. What they are in the middle of is cut off.
5. Press **Change the folder**.

An engine can ask you whether you trust the new folder. The agent then waits for you, and you answer in **Terminal** on
its page.

Old links and bookmarks go on working.

If the folder is on a disk that is not connected, connect the disk. You need not change anything then.

## Another repository

You can give any folder that could be a worksite of its own: a new clone, or another repository that the project went on
in. Hopper does not compare it with the old one. The worksite's channels, tickets, notes, routines and settings go
along, and the Foreman gets a new checkout in the new repository. Its old one is left as it is.

One thing holds the worksite where it is: an open Job whose working copy belongs to another repository than the one in
the new folder, since its unfinished work is there. Hopper names these Jobs. Close them first.

## Change only the name

The same place has the **Name** that the web app shows. Changing it restarts nobody. Left empty, it is the folder's own
name. You can also change the name together with the folder.
