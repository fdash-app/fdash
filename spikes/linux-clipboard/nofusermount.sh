# Question 5: what a system without fusermount3 gets. Run as root inside the container only to take the tool away.
. /opt/safety.sh
mv /usr/bin/fusermount3 /tmp/away
mkdir -p /tmp/m && chown trial /tmp/m
timeout 5 su trial -c "trial-fuse /tmp/m"; echo "exit $? (124 would mean it mounted and served)"
